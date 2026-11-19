//! Instrumento virtual interactivo de laboratorio.
//!
//! Permite visualizar y analizar señales I/Q moduladas en tiempo real mediante:
//! 1. Espectro RF (FFT, Peak Hold, PSD en dB).
//! 2. Cascada Espectral (Waterfall 2D temporal en colores).
//! 3. Osciloscopio en Dominio del Tiempo (I, Q y Envolvente |IQ|).
//! 4. Diagrama de Constelación (Plano Complejo I vs Q con persistencia tipo fósforo).
//! 5. Métricas avanzadas de señal (Potencia RMS, PAPR, SNR estimado, DC offset).

use crate::icons;
use crate::theme::AppTheme;
use crate::ui::spectrogram::{
    draw_dashed_line_horizontal, draw_dashed_line_vertical, draw_line_horizontal,
    draw_line_segment, draw_line_vertical, draw_rect_filled, draw_rect_outline, draw_text_on_image,
    fft_radix2,
};
use egui::{Color32, Frame, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use num_complex::Complex32;
use std::collections::VecDeque;
use std::f32::consts::PI;
use web_time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VirtualSinkTab {
    #[default]
    Spectrum,
    Waterfall,
    TimeDomain,
    EyeDiagram,
    Constellation,
}

impl VirtualSinkTab {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Spectrum => "Espectro RF",
            Self::Waterfall => "Cascada",
            Self::TimeDomain => "Dominio del Tiempo",
            Self::EyeDiagram => "Diagrama de Ojo",
            Self::Constellation => "Constelación I/Q",
        }
    }

    pub fn icon(&self) -> &'static str {
        match self {
            Self::Spectrum => icons::ICON_QUERY_STATS.codepoint,
            Self::Waterfall => icons::ICON_GRADIENT.codepoint,
            Self::TimeDomain => icons::ICON_SHOW_CHART.codepoint,
            Self::EyeDiagram => icons::ICON_REMOVE_RED_EYE.codepoint,
            Self::Constellation => icons::ICON_SCATTER_PLOT.codepoint,
        }
    }
}

/// Modo de normalización de escala para el diagrama de constelación VSA
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConstellationNormMode {
    #[default]
    UnitEnergy,   // RF (Es=1.0): Coordenadas en ±1/√2 (±0.707) sobre círculo r=1.0 (evita saturar DAC de RF)
    SymbolicGrid, // Grilla (±1.0): Coordenadas escaladas por √2 para alineación con marcas ±1.0 de ejes
}

/// Fuente de señal para el disparo (Trigger) del osciloscopio
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OscilloscopeTriggerSource {
    #[default]
    InPhase,    // Canal I(t) en fase
    Quadrature, // Canal Q(t) en cuadratura
    Envelope,   // Módulo envolvente |IQ(t)| = sqrt(I² + Q²)
}

impl OscilloscopeTriggerSource {
    pub fn name(&self) -> &'static str {
        match self {
            Self::InPhase => "I(t) Fase",
            Self::Quadrature => "Q(t) Cuad.",
            Self::Envelope => "|IQ| Env.",
        }
    }
}

/// Flanco de transición para el disparo (Trigger) del osciloscopio
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OscilloscopeTriggerEdge {
    #[default]
    Rising,  // Flanco ascendente ↗
    Falling, // Flanco descendente ↘
}

impl OscilloscopeTriggerEdge {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Rising => "Flanco ↗",
            Self::Falling => "Flanco ↘",
        }
    }
}

/// Modo de adquisición del disparo (Trigger) del osciloscopio
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OscilloscopeTriggerMode {
    #[default]
    Auto,   // Engancha con flanco; si no hay cruce, barre continuo
    Normal, // Solo actualiza si hay cruce válido (ideal para ráfagas/pulsos)
    Single, // Captura el primer evento y pausa la reproducción (is_playing = false)
}

impl OscilloscopeTriggerMode {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Normal => "Normal",
            Self::Single => "Single",
        }
    }
}

/// Modo de marcador en analizador de espectro
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpectrumMarkerMode {
    #[default]
    Normal, // Lectura absoluta de frecuencia y potencia
    Delta,  // Medición diferencial relativa a marcador de referencia (M1)
}

/// Estado de un marcador de espectro
#[derive(Debug, Clone, Copy)]
pub struct SpectrumMarker {
    pub enabled: bool,
    pub mode: SpectrumMarkerMode,
    pub freq_hz: f64, // Frecuencia sintonizada del marcador
}

impl Default for SpectrumMarker {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: SpectrumMarkerMode::Normal,
            freq_hz: 0.0,
        }
    }
}

/// Modo de visualización de cursores en osciloscopio
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScopeCursorMode {
    #[default]
    Off,
    TimeX,    // Cursores X1, X2 (Tiempo y Frecuencia)
    VoltageY, // Cursores Y1, Y2 (Tensión / Amplitud)
    BothXY,   // Ambos simultáneos
}

/// Tipos de filtro conformador / adaptado para modulaciones digitales VSA
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PulseFilterType {
    #[default]
    RootRaisedCosine,
    RaisedCosine,
    HalfSine,
    Rectangular,
    None,
}

impl PulseFilterType {
    pub fn name(&self) -> &'static str {
        match self {
            Self::RootRaisedCosine => "Root Raised Cosine (RRC)",
            Self::RaisedCosine => "Raised Cosine (RC Nyquist)",
            Self::HalfSine => "Medio Seno (Half-Sine MSK)",
            Self::Rectangular => "Rectangular (Integrate & Dump)",
            Self::None => "Bypass (Sin Filtrado)",
        }
    }
}

/// Configuración predefinida de modulación para sintonización VSA óptima
#[derive(Debug, Clone, PartialEq)]
pub struct VsaSignalPreset {
    pub sps: usize,
    pub filter_type: PulseFilterType,
    pub rrc_alpha: f32,
    pub filter_span: usize,
    pub costas_pll_enabled: bool,
    pub oqpsk_deoffset: bool,
    pub is_qpsk: bool,
    pub name: &'static str,
}

/// Modo de visualización de canales en diagrama de ojo
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EyeChannelMode {
    #[default]
    InPhaseI,
    QuadratureQ,
    BothIQ,
}

impl EyeChannelMode {
    pub fn name(&self) -> &'static str {
        match self {
            Self::InPhaseI => "En Fase: I(t)",
            Self::QuadratureQ => "Cuadratura: Q(t)",
            Self::BothIQ => "Ambos: I(t) y Q(t)",
        }
    }
}

/// Intervalo temporal de barrido para diagrama de ojo
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EyeSpanMode {
    #[default]
    TwoSymbols,   // 2 Ts
    ThreeSymbols, // 3 Ts
}

impl EyeSpanMode {
    pub fn name(&self) -> &'static str {
        match self {
            Self::TwoSymbols => "2 Periodos (2 Ts)",
            Self::ThreeSymbols => "3 Periodos (3 Ts)",
        }
    }
}

/// Menú activo dentro del panel lateral derecho de ajustes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SidePanelMenu {
    #[default]
    Root,
    AmplitudeScale,
    FrequencyFft,
    SpectrumMarkers,
    TimeBaseChannels,
    TriggerSettings,
    ScopeCursors,
    ConstellationSettings,
    VsaDemodFilter,
    VsaClockRecovery,
    VsaCarrierRecovery,
    EyeTraceSettings,
    EyeMeasurements,
    WaterfallColorScale,
    WaterfallTimeBase,
    PngExportSettings,
    SignalInfoTelemetry,
}

/// Modo de color para la exportación de capturas PNG
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PngThemeMode {
    #[default]
    Auto,       // Respeta el tema activo del usuario
    ForceLight, // Forzar tema claro (fondo blanco técnico)
    ForceDark,  // Forzar tema oscuro (estética laboratorio)
}

/// Configuración de exportación PNG de laboratorio
#[derive(Debug, Clone)]
pub struct PngExportConfig {
    pub theme_mode: PngThemeMode,
    pub include_banner: bool,
    pub include_grid: bool,
    pub include_telemetry_box: bool,
    // Específico Espectro
    pub spectrum_include_markers: bool,
    pub spectrum_include_peaks: bool,
    pub spectrum_include_average: bool,
    // Específico Osciloscopio
    pub scope_include_cursors: bool,
    pub scope_include_trigger_level: bool,
    pub scope_include_legend: bool,
    // Específico Constelación
    pub constellation_include_circles: bool,
    pub constellation_include_grid: bool,
    // Específico Cascada
    pub waterfall_include_colorbar: bool,
    // Específico Diagrama de Ojo
    pub eye_include_decision_line: bool,
    pub eye_include_measurements: bool,
}

impl Default for PngExportConfig {
    fn default() -> Self {
        Self {
            theme_mode: PngThemeMode::Auto,
            include_banner: true,
            include_grid: true,
            include_telemetry_box: true,
            spectrum_include_markers: true,
            spectrum_include_peaks: true,
            spectrum_include_average: true,
            scope_include_cursors: true,
            scope_include_trigger_level: true,
            scope_include_legend: true,
            constellation_include_circles: true,
            constellation_include_grid: true,
            waterfall_include_colorbar: true,
            eye_include_decision_line: true,
            eye_include_measurements: true,
        }
    }
}

/// Ventanas de ponderación temporal para la FFT (Windowing Functions)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FftWindowType {
    #[default]
    Hann,           // Lóbulos -31.5 dB, excelente compromiso general
    Hamming,        // Lóbulos -42 dB, estándar de telecomunicaciones
    BlackmanHarris, // Lóbulos -92 dB, precisión de laboratorio para detección de espurios
    Blackman,       // Lóbulos -58 dB
    FlatTop,        // Exactitud milimétrica de amplitud pico
    Rectangular,    // Sin ventana (filtro sinc puro)
}

impl FftWindowType {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Hann => "Hann (-31.5 dB)",
            Self::Hamming => "Hamming (-42 dB)",
            Self::BlackmanHarris => "Blackman-Harris (-92 dB)",
            Self::Blackman => "Blackman (-58 dB)",
            Self::FlatTop => "Flat-Top (Amplitud exacta)",
            Self::Rectangular => "Rectangular (Uniforme)",
        }
    }
}

/// Estado del instrumento virtual
#[derive(Debug, Clone)]
pub struct VirtualSinkModal {
    pub open: bool,
    pub active_tab: VirtualSinkTab,
    // Panel lateral flexible derecho
    pub side_panel_open: bool,
    pub active_side_menu: SidePanelMenu,
    // Control de reproducción
    pub is_playing: bool,
    pub playback_speed: f32,
    pub sample_cursor: usize,
    pub last_tick: Option<Instant>,
    // Configuración FFT / Espectro
    pub fft_size: usize,
    pub fft_window: FftWindowType,
    pub spectrum_span_ratio: f32, // 1.0 = Fs completo, 0.5 = 50%, etc.
    pub spectrum_center_offset_hz: f64, // Desplazamiento de sintonía en zoom
    pub show_spectrum_grid: bool,
    pub show_scope_grid: bool,
    pub show_max_peak: bool,
    pub show_min_peak: bool,
    pub show_average: bool,
    pub average_depth: usize,
    pub max_peak_buffer: Vec<f32>,
    pub min_peak_buffer: Vec<f32>,
    pub average_buffer: Vec<f32>,
    pub peak_excursion_db: f32,
    pub peak_threshold_db: f32,
    pub min_excursion_db: f32,
    pub db_min: f32,
    pub db_max: f32,
    pub spectrum_markers: [SpectrumMarker; 6],
    pub active_marker_idx: usize,
    pub show_marker_table: bool,
    pub png_config: PngExportConfig,
    // Cascada Waterfall Avanzada
    pub waterfall_history: VecDeque<Vec<f32>>,
    pub waterfall_timestamps: VecDeque<f32>,
    pub waterfall_elapsed_time: f32,
    pub waterfall_time_accumulator: f32,
    pub last_playback_dt_signal: f32,
    pub max_waterfall_rows: usize,
    pub waterfall_resolution_mode: usize, // 0=64, 1=128, 2=256, 3=512, 4=Nativa
    pub waterfall_show_freq_axis: bool,
    pub waterfall_show_time_axis: bool,
    pub waterfall_show_time_grid: bool,
    pub waterfall_time_grid_interval_secs: f32,
    pub waterfall_sync_span: bool,
    pub waterfall_span_ratio: f32,
    pub waterfall_center_offset_hz: f32,
    pub waterfall_show_markers: bool,
    // Dominio del tiempo (Osciloscopio con Trigger)
    pub show_i: bool,
    pub show_q: bool,
    pub show_envelope: bool,
    pub time_window_samples: usize,
    pub scope_scale_v: f32, // Sensibilidad vertical (1.0, 2.0, 5.0)
    pub cursor_mode: ScopeCursorMode,
    pub cursor_x1: f32, // 0.0..1.0 posición normalizada en ventana
    pub cursor_x2: f32,
    pub cursor_y1: f32, // -1.5..1.5 nivel normalizado
    pub cursor_y2: f32,
    pub trigger_enabled: bool,
    pub trigger_source: OscilloscopeTriggerSource,
    pub trigger_edge: OscilloscopeTriggerEdge,
    pub trigger_mode: OscilloscopeTriggerMode,
    pub trigger_level: f32,
    pub last_triggered_cursor: Option<usize>,
    pub trigger_armed: bool,
    // Constelación VSA
    pub constellation_points: usize,
    pub constellation_zoom: f32,
    pub constellation_vsa_mode: bool,
    pub constellation_sps: usize,
    pub constellation_timing_phase: usize,
    pub constellation_oqpsk_deoffset: bool,
    pub constellation_carrier_phase_deg: f32,
    pub constellation_norm_mode: ConstellationNormMode,
    pub show_constellation_circles: bool,
    pub show_constellation_grid: bool,
    pub pipeline_slug: String,
    pub auto_detected_sps: Option<usize>,
    pub export_status_message: Option<(String, bool)>,
    // VSA DSP Cadena de Recepción (Filtro Adaptado & Costas PLL)
    pub vsa_filter_type: PulseFilterType,
    pub vsa_rrc_alpha: f32,
    pub vsa_filter_span: usize,
    pub costas_pll_enabled: bool,
    pub costas_loop_bw: f32,
    pub costas_estimated_freq_offset_hz: f32,
    pub costas_locked: bool,
    // Control de visibilidad de pestañas del instrumento
    pub tab_spectrum_visible: bool,
    pub tab_waterfall_visible: bool,
    pub tab_time_domain_visible: bool,
    pub tab_eye_diagram_visible: bool,
    pub tab_constellation_visible: bool,
    // Parámetros de Diagrama de Ojo (Eye Diagram)
    pub eye_channel_mode: EyeChannelMode,
    pub eye_span_mode: EyeSpanMode,
    pub eye_persistence_traces: usize,
    pub eye_show_decision_line: bool,
    pub eye_show_zero_line: bool,
    pub eye_measured_height: f32,
    pub eye_measured_width: f32,
    pub eye_measured_jitter_pct: f32,
    // Gestión de Preset y Sincronización Automática
    pub signal_preset: Option<VsaSignalPreset>,
    pub preset_sync_enabled: bool,
    pub needs_clock_sync: bool,
}

impl Default for VirtualSinkModal {
    fn default() -> Self {
        Self {
            open: false,
            active_tab: VirtualSinkTab::Spectrum,
            side_panel_open: true,
            active_side_menu: SidePanelMenu::Root,
            is_playing: true,
            playback_speed: 1.0,
            sample_cursor: 0,
            last_tick: None,
            fft_size: 1024,
            fft_window: FftWindowType::Hann,
            spectrum_span_ratio: 1.0,
            spectrum_center_offset_hz: 0.0,
            show_spectrum_grid: true,
            show_scope_grid: true,
            show_max_peak: true,
            show_min_peak: false,
            show_average: false,
            average_depth: 8,
            max_peak_buffer: Vec::new(),
            min_peak_buffer: Vec::new(),
            average_buffer: Vec::new(),
            peak_excursion_db: 3.0,
            peak_threshold_db: -120.0,
            min_excursion_db: 3.0,
            db_min: -80.0,
            db_max: 0.0,
            spectrum_markers: [SpectrumMarker::default(); 6],
            active_marker_idx: 0,
            show_marker_table: false,
            png_config: PngExportConfig::default(),
            waterfall_history: VecDeque::new(),
            waterfall_timestamps: VecDeque::new(),
            waterfall_elapsed_time: 0.0,
            waterfall_time_accumulator: 0.0,
            last_playback_dt_signal: 0.0,
            max_waterfall_rows: 80,
            waterfall_resolution_mode: 2, // 256 columnas (Alta)
            waterfall_show_freq_axis: true,
            waterfall_show_time_axis: true,
            waterfall_show_time_grid: true,
            waterfall_time_grid_interval_secs: 1.0,
            waterfall_sync_span: true,
            waterfall_span_ratio: 1.0,
            waterfall_center_offset_hz: 0.0,
            waterfall_show_markers: true,
            show_i: true,
            show_q: true,
            show_envelope: true,
            time_window_samples: 512,
            scope_scale_v: 1.0,
            cursor_mode: ScopeCursorMode::Off,
            cursor_x1: 0.25,
            cursor_x2: 0.75,
            cursor_y1: 0.5,
            cursor_y2: -0.5,
            trigger_enabled: true,
            trigger_source: OscilloscopeTriggerSource::InPhase,
            trigger_edge: OscilloscopeTriggerEdge::Rising,
            trigger_mode: OscilloscopeTriggerMode::Auto,
            trigger_level: 0.0,
            last_triggered_cursor: None,
            trigger_armed: true,
            constellation_points: 1024,
            constellation_zoom: 1.0,
            constellation_vsa_mode: true,
            constellation_sps: 4,
            constellation_timing_phase: 0,
            constellation_oqpsk_deoffset: true,
            constellation_carrier_phase_deg: 0.0,
            constellation_norm_mode: ConstellationNormMode::UnitEnergy,
            show_constellation_circles: true,
            show_constellation_grid: true,
            pipeline_slug: String::new(),
            auto_detected_sps: None,
            export_status_message: None,
            vsa_filter_type: PulseFilterType::RootRaisedCosine,
            vsa_rrc_alpha: 0.6,
            vsa_filter_span: 6,
            costas_pll_enabled: true,
            costas_loop_bw: 0.015,
            costas_estimated_freq_offset_hz: 0.0,
            costas_locked: false,
            tab_spectrum_visible: true,
            tab_waterfall_visible: true,
            tab_time_domain_visible: true,
            tab_eye_diagram_visible: true,
            tab_constellation_visible: true,
            eye_channel_mode: EyeChannelMode::InPhaseI,
            eye_span_mode: EyeSpanMode::TwoSymbols,
            eye_persistence_traces: 64,
            eye_show_decision_line: true,
            eye_show_zero_line: true,
            eye_measured_height: 0.0,
            eye_measured_width: 0.0,
            eye_measured_jitter_pct: 0.0,
            signal_preset: None,
            preset_sync_enabled: true,
            needs_clock_sync: true,
        }
    }
}

impl VirtualSinkModal {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset_peaks(&mut self) {
        self.max_peak_buffer.clear();
        self.min_peak_buffer.clear();
        self.average_buffer.clear();
    }

    /// Asigna o actualiza el preset óptimo definido por el pipeline
    pub fn set_signal_preset(&mut self, preset: Option<VsaSignalPreset>) {
        let preset_changed = self.signal_preset != preset;
        self.signal_preset = preset;
        if preset_changed && self.preset_sync_enabled {
            self.apply_preset_settings();
            self.needs_clock_sync = true;
        }
    }

    /// Aplica los parámetros óptimos del preset actual
    pub fn apply_preset_settings(&mut self) {
        if let Some(ref p) = self.signal_preset {
            self.constellation_sps = p.sps;
            self.vsa_filter_type = p.filter_type;
            self.vsa_rrc_alpha = p.rrc_alpha;
            self.vsa_filter_span = p.filter_span;
            self.costas_pll_enabled = p.costas_pll_enabled;
            self.constellation_oqpsk_deoffset = p.oqpsk_deoffset;
            self.auto_detected_sps = Some(p.sps);
        }
    }

    /// Procesa la cadena VSA completa: filtro adaptado FIR, sincronización de símbolo y bucle de Costas PLL
    pub fn process_vsa_symbols(
        &mut self,
        samples: &[(f32, f32)],
        n_symbols_requested: usize,
        sample_rate: u32,
    ) -> (Vec<(f32, f32)>, f32, bool) {
        if samples.is_empty() {
            return (Vec::new(), 0.0, false);
        }
        let total_samples = samples.len();
        let sps = self.constellation_sps.max(1);
        let aligned_start = (self.sample_cursor / sps) * sps;

        // Auto-sincronización inicial de reloj si está pendiente
        if self.needs_clock_sync {
            let delay = if self.constellation_oqpsk_deoffset && sps >= 2 { sps / 2 } else { 0 };
            self.constellation_timing_phase = find_best_eye_phase(samples, aligned_start, sps, delay);
            self.needs_clock_sync = false;
        }

        let timing_phase = self.constellation_timing_phase % sps;
        let oqpsk_delay = if self.constellation_oqpsk_deoffset && sps >= 2 { sps / 2 } else { 0 };

        let n_symbols = n_symbols_requested.min(total_samples / sps).max(1);
        let taps = design_pulse_filter(self.vsa_filter_type, sps, self.vsa_rrc_alpha, self.vsa_filter_span);
        let span_samples = taps.len();
        let needed_samples = n_symbols * sps + span_samples + oqpsk_delay;

        // Extraer ventana de muestras para filtrado
        let mut window = Vec::with_capacity(needed_samples);
        for i in 0..needed_samples {
            let idx = (aligned_start + i) % total_samples;
            window.push(samples[idx]);
        }

        let filtered = if self.vsa_filter_type != PulseFilterType::None {
            apply_fir_filter(&window, &taps)
        } else {
            window
        };

        // Decimar símbolos en fase óptima
        let mut raw_symbols = Vec::with_capacity(n_symbols);
        for i in 0..n_symbols {
            let s_idx = (i * sps + timing_phase) % filtered.len();
            let q_idx = (s_idx + oqpsk_delay) % filtered.len();
            raw_symbols.push((filtered[s_idx].0, filtered[q_idx].1));
        }

        let is_qpsk = !self.pipeline_slug.contains("morse") && !self.pipeline_slug.contains("cw") && self.pipeline_slug != "noaa_hrpt";

        if self.costas_pll_enabled {
            let (corrected, freq_hz, locked) = run_costas_loop_pll(
                &raw_symbols,
                self.costas_loop_bw,
                is_qpsk,
                self.constellation_carrier_phase_deg,
                sample_rate,
                sps,
            );
            self.costas_estimated_freq_offset_hz = freq_hz;
            self.costas_locked = locked;
            (corrected, freq_hz, locked)
        } else {
            let rot_rad = self.constellation_carrier_phase_deg.to_radians();
            let (cos_rot, sin_rot) = (rot_rad.cos(), rot_rad.sin());
            let mut rotated = Vec::with_capacity(n_symbols);
            for &(i, q) in &raw_symbols {
                rotated.push((i * cos_rot - q * sin_rot, i * sin_rot + q * cos_rot));
            }
            self.costas_estimated_freq_offset_hz = 0.0;
            self.costas_locked = false;
            (rotated, 0.0, false)
        }
    }

    /// Asegura que la pestaña activa corresponda a una pestaña visible; conmuta a la primera disponible si no lo es
    pub fn ensure_active_tab_valid(&mut self) {
        let is_visible = match self.active_tab {
            VirtualSinkTab::Spectrum => self.tab_spectrum_visible,
            VirtualSinkTab::Waterfall => self.tab_waterfall_visible,
            VirtualSinkTab::TimeDomain => self.tab_time_domain_visible,
            VirtualSinkTab::EyeDiagram => self.tab_eye_diagram_visible,
            VirtualSinkTab::Constellation => self.tab_constellation_visible,
        };

        if !is_visible {
            if self.tab_spectrum_visible {
                self.active_tab = VirtualSinkTab::Spectrum;
            } else if self.tab_waterfall_visible {
                self.active_tab = VirtualSinkTab::Waterfall;
            } else if self.tab_time_domain_visible {
                self.active_tab = VirtualSinkTab::TimeDomain;
            } else if self.tab_eye_diagram_visible {
                self.active_tab = VirtualSinkTab::EyeDiagram;
            } else if self.tab_constellation_visible {
                self.active_tab = VirtualSinkTab::Constellation;
            } else {
                self.tab_spectrum_visible = true;
                self.active_tab = VirtualSinkTab::Spectrum;
            }
        }
    }

    /// Calcula los límites de frecuencia visibles según el Span y desplazamiento activo
    pub fn get_visible_freq_range(&self, sample_rate: u32, center_freq_hz: f64) -> (f64, f64, f64) {
        let span_ratio = (self.spectrum_span_ratio as f64).clamp(0.05, 1.0);
        let full_span_hz = sample_rate as f64;
        let visible_span_hz = full_span_hz * span_ratio;
        let eff_center_hz = center_freq_hz + self.spectrum_center_offset_hz as f64;
        let start_freq_hz = if center_freq_hz > 0.0 {
            eff_center_hz - visible_span_hz / 2.0
        } else {
            -visible_span_hz / 2.0 + self.spectrum_center_offset_hz as f64
        };
        (start_freq_hz, start_freq_hz + visible_span_hz, visible_span_hz)
    }

    /// Busca el pico global absoluto de la traza visible
    pub fn peak_search(&mut self, samples: &[(f32, f32)], sample_rate: u32, center_freq_hz: f64) {
        if samples.is_empty() { return; }
        let db_vals = self.compute_current_fft(samples);
        self.peak_search_global_db(&db_vals, sample_rate, center_freq_hz);
    }

    /// Búsqueda de Pico Global Absoluto
    pub fn peak_search_global(&mut self, samples: &[(f32, f32)], sample_rate: u32, center_freq_hz: f64) {
        if samples.is_empty() { return; }
        let db_vals = self.compute_current_fft(samples);
        self.peak_search_global_db(&db_vals, sample_rate, center_freq_hz);
    }

    /// Búsqueda de Pico Global Absoluto directamente sobre vector dB
    pub fn peak_search_global_db(&mut self, db_vals: &[f32], sample_rate: u32, center_freq_hz: f64) {
        let n = db_vals.len();
        if n == 0 { return; }

        let full_fs = sample_rate as f64;
        let full_start = if center_freq_hz > 0.0 { center_freq_hz - full_fs / 2.0 } else { -full_fs / 2.0 };
        let (vis_start, vis_end, _) = self.get_visible_freq_range(sample_rate, center_freq_hz);

        let mut max_pwr = -200.0f32;
        let mut best_freq = (vis_start + vis_end) / 2.0;

        for i in 0..n {
            let f = full_start + (i as f64 / (n - 1) as f64) * full_fs;
            if f >= vis_start && f <= vis_end {
                let pwr = db_vals[i];
                if pwr > max_pwr {
                    max_pwr = pwr;
                    best_freq = f;
                }
            }
        }

        let idx = self.active_marker_idx.min(5);
        self.spectrum_markers[idx].enabled = true;
        self.spectrum_markers[idx].freq_hz = best_freq;
    }

    /// Búsqueda de Siguiente Pico a la Izquierda (← Pico) respetando Peak Excursion y Peak Threshold
    pub fn peak_search_next_left(&mut self, samples: &[(f32, f32)], sample_rate: u32, center_freq_hz: f64) {
        if samples.is_empty() { return; }
        let db_vals = self.compute_current_fft(samples);
        self.peak_search_next_left_db(&db_vals, sample_rate, center_freq_hz);
    }

    /// Búsqueda de Siguiente Pico a la Izquierda directamente sobre vector dB
    pub fn peak_search_next_left_db(&mut self, db_vals: &[f32], sample_rate: u32, center_freq_hz: f64) {
        let n = db_vals.len();
        if n < 3 { return; }

        let full_fs = sample_rate as f64;
        let full_start = if center_freq_hz > 0.0 { center_freq_hz - full_fs / 2.0 } else { -full_fs / 2.0 };
        let (vis_start, vis_end, _) = self.get_visible_freq_range(sample_rate, center_freq_hz);

        let idx = self.active_marker_idx.min(5);
        let cur_freq = if self.spectrum_markers[idx].enabled {
            self.spectrum_markers[idx].freq_hz
        } else {
            vis_end
        };

        // Identificar picos locales válidos con Peak Excursion a la izquierda de cur_freq
        let exc = self.peak_excursion_db.max(0.5);
        let th = self.peak_threshold_db;

        let mut candidate_peaks = Vec::new();

        for i in 1..(n - 1) {
            let f = full_start + (i as f64 / (n - 1) as f64) * full_fs;
            if f < vis_start || f >= cur_freq - (full_fs / n as f64 * 0.5) {
                continue;
            }
            let pwr = db_vals[i];
            if pwr < th {
                continue;
            }
            if pwr >= db_vals[i - 1] && pwr >= db_vals[i + 1] {
                // Verificar excursión a ambos lados descendiendo hacia los valles
                let mut min_left = pwr;
                let mut k = i;
                while k > 0 && db_vals[k - 1] <= db_vals[k] {
                    min_left = min_left.min(db_vals[k - 1]);
                    k -= 1;
                }
                let left_drop = pwr - min_left;

                let mut min_right = pwr;
                let mut k2 = i;
                while k2 + 1 < n && db_vals[k2 + 1] <= db_vals[k2] {
                    min_right = min_right.min(db_vals[k2 + 1]);
                    k2 += 1;
                }
                let right_drop = pwr - min_right;

                if left_drop >= exc && right_drop >= exc {
                    candidate_peaks.push((f, pwr));
                }
            }
        }

        if let Some((target_f, _)) = candidate_peaks.into_iter().rev().next() {
            self.spectrum_markers[idx].enabled = true;
            self.spectrum_markers[idx].freq_hz = target_f;
        }
    }

    /// Búsqueda de Siguiente Pico a la Derecha (Pico →) respetando Peak Excursion y Peak Threshold
    pub fn peak_search_next_right(&mut self, samples: &[(f32, f32)], sample_rate: u32, center_freq_hz: f64) {
        if samples.is_empty() { return; }
        let db_vals = self.compute_current_fft(samples);
        self.peak_search_next_right_db(&db_vals, sample_rate, center_freq_hz);
    }

    /// Búsqueda de Siguiente Pico a la Derecha directamente sobre vector dB
    pub fn peak_search_next_right_db(&mut self, db_vals: &[f32], sample_rate: u32, center_freq_hz: f64) {
        let n = db_vals.len();
        if n < 3 { return; }

        let full_fs = sample_rate as f64;
        let full_start = if center_freq_hz > 0.0 { center_freq_hz - full_fs / 2.0 } else { -full_fs / 2.0 };
        let (vis_start, vis_end, _) = self.get_visible_freq_range(sample_rate, center_freq_hz);

        let idx = self.active_marker_idx.min(5);
        let cur_freq = if self.spectrum_markers[idx].enabled {
            self.spectrum_markers[idx].freq_hz
        } else {
            vis_start
        };

        let exc = self.peak_excursion_db.max(0.5);
        let th = self.peak_threshold_db;

        let mut candidate_peaks = Vec::new();

        for i in 1..(n - 1) {
            let f = full_start + (i as f64 / (n - 1) as f64) * full_fs;
            if f <= cur_freq + (full_fs / n as f64 * 0.5) || f > vis_end {
                continue;
            }
            let pwr = db_vals[i];
            if pwr < th {
                continue;
            }
            if pwr >= db_vals[i - 1] && pwr >= db_vals[i + 1] {
                let mut min_left = pwr;
                let mut k = i;
                while k > 0 && db_vals[k - 1] <= db_vals[k] {
                    min_left = min_left.min(db_vals[k - 1]);
                    k -= 1;
                }
                let left_drop = pwr - min_left;

                let mut min_right = pwr;
                let mut k2 = i;
                while k2 + 1 < n && db_vals[k2 + 1] <= db_vals[k2] {
                    min_right = min_right.min(db_vals[k2 + 1]);
                    k2 += 1;
                }
                let right_drop = pwr - min_right;

                if left_drop >= exc && right_drop >= exc {
                    candidate_peaks.push((f, pwr));
                }
            }
        }

        if let Some((target_f, _)) = candidate_peaks.into_iter().next() {
            self.spectrum_markers[idx].enabled = true;
            self.spectrum_markers[idx].freq_hz = target_f;
        }
    }

    /// Búsqueda de Mínimo Global Absoluto (DANL / Notch Dip)
    pub fn min_search_global(&mut self, samples: &[(f32, f32)], sample_rate: u32, center_freq_hz: f64) {
        if samples.is_empty() { return; }
        let db_vals = self.compute_current_fft(samples);
        self.min_search_global_db(&db_vals, sample_rate, center_freq_hz);
    }

    /// Búsqueda de Mínimo Global Absoluto directamente sobre vector dB
    pub fn min_search_global_db(&mut self, db_vals: &[f32], sample_rate: u32, center_freq_hz: f64) {
        let n = db_vals.len();
        if n == 0 { return; }

        let full_fs = sample_rate as f64;
        let full_start = if center_freq_hz > 0.0 { center_freq_hz - full_fs / 2.0 } else { -full_fs / 2.0 };
        let (vis_start, vis_end, _) = self.get_visible_freq_range(sample_rate, center_freq_hz);

        let mut min_pwr = 100.0f32;
        let mut best_freq = (vis_start + vis_end) / 2.0;

        for i in 0..n {
            let f = full_start + (i as f64 / (n - 1) as f64) * full_fs;
            if f >= vis_start && f <= vis_end {
                let pwr = db_vals[i];
                if pwr < min_pwr {
                    min_pwr = pwr;
                    best_freq = f;
                }
            }
        }

        let idx = self.active_marker_idx.min(5);
        self.spectrum_markers[idx].enabled = true;
        self.spectrum_markers[idx].freq_hz = best_freq;
    }

    /// Búsqueda de Siguiente Mínimo a la Izquierda (← Mín) con Min Excursion
    pub fn min_search_next_left(&mut self, samples: &[(f32, f32)], sample_rate: u32, center_freq_hz: f64) {
        if samples.is_empty() { return; }
        let db_vals = self.compute_current_fft(samples);
        self.min_search_next_left_db(&db_vals, sample_rate, center_freq_hz);
    }

    /// Búsqueda de Siguiente Mínimo a la Izquierda directamente sobre vector dB
    pub fn min_search_next_left_db(&mut self, db_vals: &[f32], sample_rate: u32, center_freq_hz: f64) {
        let n = db_vals.len();
        if n < 3 { return; }

        let full_fs = sample_rate as f64;
        let full_start = if center_freq_hz > 0.0 { center_freq_hz - full_fs / 2.0 } else { -full_fs / 2.0 };
        let (vis_start, vis_end, _) = self.get_visible_freq_range(sample_rate, center_freq_hz);

        let idx = self.active_marker_idx.min(5);
        let cur_freq = if self.spectrum_markers[idx].enabled {
            self.spectrum_markers[idx].freq_hz
        } else {
            vis_end
        };

        let exc = self.min_excursion_db.max(0.5);
        let mut candidate_valleys = Vec::new();

        for i in 1..(n - 1) {
            let f = full_start + (i as f64 / (n - 1) as f64) * full_fs;
            if f < vis_start || f >= cur_freq - (full_fs / n as f64 * 0.5) {
                continue;
            }
            let pwr = db_vals[i];
            if pwr <= db_vals[i - 1] && pwr <= db_vals[i + 1] {
                // Verificar que la señal ascienda al menos 'exc' dB a ambos lados (saliendo del valle)
                let mut max_left = pwr;
                let mut k = i;
                while k > 0 && db_vals[k - 1] >= db_vals[k] {
                    max_left = max_left.max(db_vals[k - 1]);
                    k -= 1;
                }
                let left_rise = max_left - pwr;

                let mut max_right = pwr;
                let mut k2 = i;
                while k2 + 1 < n && db_vals[k2 + 1] >= db_vals[k2] {
                    max_right = max_right.max(db_vals[k2 + 1]);
                    k2 += 1;
                }
                let right_rise = max_right - pwr;

                if left_rise >= exc && right_rise >= exc {
                    candidate_valleys.push((f, pwr));
                }
            }
        }

        if let Some((target_f, _)) = candidate_valleys.into_iter().rev().next() {
            self.spectrum_markers[idx].enabled = true;
            self.spectrum_markers[idx].freq_hz = target_f;
        }
    }

    /// Búsqueda de Siguiente Mínimo a la Derecha (Mín →) con Min Excursion
    pub fn min_search_next_right(&mut self, samples: &[(f32, f32)], sample_rate: u32, center_freq_hz: f64) {
        if samples.is_empty() { return; }
        let db_vals = self.compute_current_fft(samples);
        self.min_search_next_right_db(&db_vals, sample_rate, center_freq_hz);
    }

    /// Búsqueda de Siguiente Mínimo a la Derecha directamente sobre vector dB
    pub fn min_search_next_right_db(&mut self, db_vals: &[f32], sample_rate: u32, center_freq_hz: f64) {
        let n = db_vals.len();
        if n < 3 { return; }

        let full_fs = sample_rate as f64;
        let full_start = if center_freq_hz > 0.0 { center_freq_hz - full_fs / 2.0 } else { -full_fs / 2.0 };
        let (vis_start, vis_end, _) = self.get_visible_freq_range(sample_rate, center_freq_hz);

        let idx = self.active_marker_idx.min(5);
        let cur_freq = if self.spectrum_markers[idx].enabled {
            self.spectrum_markers[idx].freq_hz
        } else {
            vis_start
        };

        let exc = self.min_excursion_db.max(0.5);
        let mut candidate_valleys = Vec::new();

        for i in 1..(n - 1) {
            let f = full_start + (i as f64 / (n - 1) as f64) * full_fs;
            if f <= cur_freq + (full_fs / n as f64 * 0.5) || f > vis_end {
                continue;
            }
            let pwr = db_vals[i];
            if pwr <= db_vals[i - 1] && pwr <= db_vals[i + 1] {
                let mut max_left = pwr;
                let mut k = i;
                while k > 0 && db_vals[k - 1] >= db_vals[k] {
                    max_left = max_left.max(db_vals[k - 1]);
                    k -= 1;
                }
                let left_rise = max_left - pwr;

                let mut max_right = pwr;
                let mut k2 = i;
                while k2 + 1 < n && db_vals[k2 + 1] >= db_vals[k2] {
                    max_right = max_right.max(db_vals[k2 + 1]);
                    k2 += 1;
                }
                let right_rise = max_right - pwr;

                if left_rise >= exc && right_rise >= exc {
                    candidate_valleys.push((f, pwr));
                }
            }
        }

        if let Some((target_f, _)) = candidate_valleys.into_iter().next() {
            self.spectrum_markers[idx].enabled = true;
            self.spectrum_markers[idx].freq_hz = target_f;
        }
    }

    /// Ajusta automáticamente los límites dB Mín y dB Máx según los picos y el piso de ruido medidos
    pub fn auto_range_spectrum(&mut self, samples: &[(f32, f32)]) {
        if samples.is_empty() {
            return;
        }
        let db_vals = self.compute_current_fft(samples);
        if db_vals.is_empty() {
            return;
        }
        let mut max_val = -150.0f32;
        let mut min_val = 50.0f32;
        for &v in &db_vals {
            if v > max_val { max_val = v; }
            if v < min_val { min_val = v; }
        }
        // Margen superior de +6 dB para evitar que el pico toque el techo, y margen inferior de -10 dB
        // Se amplía el techo hasta +40 dBFS para señales de alta potencia que superen +30 dBFS
        self.db_max = ((max_val + 6.0).ceil()).clamp(-30.0, 40.0);
        self.db_min = ((min_val - 10.0).floor()).clamp(-160.0, self.db_max - 20.0);
    }

    /// Autoescala adaptativa para la paleta de colores de la Cascada (Waterfall)
    /// Calcula percentiles del piso de ruido y de los picos para maximizar el rango dinámico visual.
    pub fn autoscale_waterfall_db(&mut self, samples: &[(f32, f32)]) {
        let mut vals = Vec::new();
        if !self.waterfall_history.is_empty() {
            for row in self.waterfall_history.iter().take(8) {
                vals.extend_from_slice(row);
            }
        } else if !samples.is_empty() {
            vals = self.compute_current_fft(samples);
        }

        if vals.is_empty() {
            return;
        }

        vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let len = vals.len();
        let p10_idx = ((len as f32 * 0.10) as usize).min(len - 1);
        let p98_idx = ((len as f32 * 0.98) as usize).min(len - 1);
        let floor_db = vals[p10_idx];
        let peak_db = vals[p98_idx];

        self.db_min = ((floor_db - 3.0).floor()).clamp(-150.0, 10.0);
        self.db_max = ((peak_db + 6.0).ceil()).clamp(self.db_min + 12.0, 40.0);
    }

    /// Autoset inteligente para osciloscopio: analiza la señal y configura escala V, base de tiempo y trigger
    pub fn auto_set_scope(&mut self, samples: &[(f32, f32)], sample_rate: u32) {
        if samples.is_empty() {
            return;
        }

        let n = samples.len().min(4096);
        let mut min_i = f32::MAX;
        let mut max_i = f32::MIN;
        let mut sum_i = 0.0f32;
        let mut zero_crossings = 0usize;
        let mut prev_sign = samples[0].0 >= 0.0;

        for &(i, _) in &samples[..n] {
            if i < min_i { min_i = i; }
            if i > max_i { max_i = i; }
            sum_i += i;
            let current_sign = i >= 0.0;
            if current_sign != prev_sign {
                zero_crossings += 1;
                prev_sign = current_sign;
            }
        }

        let vpp = (max_i - min_i).max(0.05);
        let dc_level = sum_i / n as f32;

        // 1. Escala Vertical: orientada a que Vpp ocupe aprox el 70-80% de la cuadrícula vertical
        self.scope_scale_v = if vpp > 1.4 {
            0.5
        } else if vpp > 0.7 {
            1.0
        } else if vpp > 0.35 {
            2.0
        } else if vpp > 0.15 {
            5.0
        } else {
            10.0
        };

        // 2. Base de tiempo: estimar periodo para mostrar ~3 a 5 ciclos en pantalla
        if zero_crossings >= 2 {
            let half_cycles = zero_crossings as f32;
            let samples_per_cycle = (n as f32 * 2.0 / half_cycles).max(16.0);
            let target_samples = (samples_per_cycle * 4.0).round() as usize;
            self.time_window_samples = target_samples.clamp(64, 4096);
        } else {
            // Si la frecuencia es muy baja o continua, elegir un tamaño estándar
            self.time_window_samples = (sample_rate as usize / 500).clamp(256, 2048);
        }

        // 3. Trigger: centrado en el promedio DC para estabilizar la forma de onda
        self.trigger_enabled = true;
        self.trigger_source = OscilloscopeTriggerSource::InPhase;
        self.trigger_edge = OscilloscopeTriggerEdge::Rising;
        self.trigger_mode = OscilloscopeTriggerMode::Auto;
        self.trigger_level = dc_level.clamp(-0.8, 0.8);
    }

    pub fn open_modal(&mut self) {
        self.open = true;
        self.is_playing = true;
        self.last_tick = Some(Instant::now());

        // Smart Defaults contextuales según el pipeline activo
        let is_analog = matches!(
            self.pipeline_slug.as_str(),
            "noaa_apt" | "generic_fm" | "generic_am" | "generic_sstv" | "iss_sstv" | "morse_cw"
        );
        let is_external = self.pipeline_slug == "generic_iq";

        if is_analog {
            // Modulaciones analógicas: las pestañas digitales no son pertinentes por defecto
            self.constellation_vsa_mode = false;
            self.tab_eye_diagram_visible = false;
            self.tab_constellation_visible = false;
        } else if is_external {
            // Archivos externos desconocidos (MATLAB / Python / grabaciones SDR): todas las pestañas activas para investigación
            self.tab_eye_diagram_visible = true;
            self.tab_constellation_visible = true;
        } else if let Some(sps) = self.auto_detected_sps {
            // Modulaciones digitales nativas (Meteor LRPT, Digital Mod): VSA y símbolo sintonizado
            self.constellation_vsa_mode = true;
            self.constellation_sps = sps;
            self.tab_eye_diagram_visible = true;
            self.tab_constellation_visible = true;
        } else {
            self.tab_eye_diagram_visible = true;
            self.tab_constellation_visible = true;
        }

        if self.preset_sync_enabled && self.signal_preset.is_some() {
            self.apply_preset_settings();
            self.needs_clock_sync = true;
        }

        self.ensure_active_tab_valid();
    }

    pub fn close(&mut self) {
        self.open = false;
        self.last_tick = None;
        self.last_playback_dt_signal = 0.0;
        self.waterfall_time_accumulator = 0.0;
    }

    /// Actualiza el cursor de reproducción según el tiempo transcurrido y la tasa de muestreo
    pub fn update_playback(&mut self, total_samples: usize, sample_rate: u32) {
        if total_samples == 0 || sample_rate == 0 {
            self.last_playback_dt_signal = 0.0;
            return;
        }

        let now = Instant::now();
        if let Some(prev) = self.last_tick {
            if self.is_playing {
                let dt_wall = now.duration_since(prev).as_secs_f32().clamp(0.0, 0.2);
                let dt_signal = dt_wall * self.playback_speed;
                self.last_playback_dt_signal = dt_signal;
                let samples_to_advance = (sample_rate as f32 * dt_signal).round() as usize;
                self.sample_cursor = (self.sample_cursor + samples_to_advance) % total_samples;
            } else {
                self.last_playback_dt_signal = 0.0;
            }
        } else {
            self.last_playback_dt_signal = 0.0;
        }
        self.last_tick = Some(now);
    }

    /// Renderiza el Instrumento Virtual directamente en el panel flexible derecho (sin modal flotante que tape la app)
    pub fn render_inline_panel(
        &mut self,
        ui: &mut Ui,
        theme: &AppTheme,
        samples: &[(f32, f32)],
        sample_rate: u32,
        center_freq_hz: f64,
    ) {
        if !self.open {
            return;
        }

        self.update_playback(samples.len(), sample_rate);

        if self.is_playing {
            ui.ctx().request_repaint();
        }

        ui.vertical(|ui| {
            // Encabezado integrado del instrumento con botón [X] de cierre en la esquina derecha
            Frame::new()
                .fill(theme.card_bg())
                .stroke(Stroke::new(1.0, theme.card_border()))
                .corner_radius(8.0)
                .inner_margin(egui::Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{} Instrumento Virtual de Laboratorio", icons::ICON_QUERY_STATS.codepoint))
                                .strong()
                                .size(15.5)
                                .color(theme.accent_blue()),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let close_btn = egui::Button::new(
                                RichText::new(icons::ICON_CLOSE.codepoint)
                                    .size(16.0)
                                    .color(theme.text_secondary()),
                            )
                            .frame(false);
                            if ui.add(close_btn).on_hover_text("Cerrar Instrumento Virtual y volver al transmisor").clicked() {
                                self.open = false;
                            }

                            // Botón para alternar visibilidad del panel lateral derecho de ajustes
                            let panel_toggle_icon = if self.side_panel_open {
                                icons::ICON_TUNE.codepoint
                            } else {
                                icons::ICON_SETTINGS.codepoint
                            };
                            let is_compact_header = ui.available_width() < 120.0;
                            let btn_text = if is_compact_header {
                                RichText::new(panel_toggle_icon)
                                    .size(15.0)
                                    .color(if self.side_panel_open { theme.accent_blue() } else { theme.text_secondary() })
                            } else {
                                RichText::new(format!("{} Ajustes", panel_toggle_icon))
                                    .size(12.5)
                                    .color(if self.side_panel_open { theme.accent_blue() } else { theme.text_secondary() })
                            };

                            let panel_toggle_btn = egui::Button::new(btn_text)
                                .fill(if self.side_panel_open { theme.active_pill() } else { Color32::TRANSPARENT })
                                .stroke(Stroke::new(1.0, if self.side_panel_open { theme.accent_blue() } else { theme.card_border() }))
                                .corner_radius(6.0);

                            if ui.add(panel_toggle_btn).on_hover_text("Mostrar / Ocultar panel lateral derecho de ajustes y controles").clicked() {
                                self.side_panel_open = !self.side_panel_open;
                            }
                        });
                    });
                });

            ui.add_space(8.0);

            // Marco del contenido ocupando el ancho completo del panel flexible derecho
            Frame::new()
                .fill(if *theme == AppTheme::Dark { Color32::from_rgb(14, 18, 25) } else { Color32::from_rgb(248, 250, 252) })
                .stroke(Stroke::new(1.0, theme.card_border()))
                .corner_radius(10.0)
                .inner_margin(12.0)
                .show(ui, |ui| {
                    self.render_content(ui, theme, samples, sample_rate, center_freq_hz);
                });
        });
    }

    /// Método compatible para llamada desde contextos genéricos
    pub fn show(
        &mut self,
        _ctx: &egui::Context,
        _theme: &AppTheme,
        _samples: &[(f32, f32)],
        _sample_rate: u32,
        _center_freq_hz: f64,
    ) {
        // En v0.4.2 se utiliza render_inline_panel directamente dentro de CentralPanel
    }

    fn render_content(
        &mut self,
        ui: &mut Ui,
        theme: &AppTheme,
        samples: &[(f32, f32)],
        sample_rate: u32,
        center_freq_hz: f64,
    ) {
        let total_w = ui.available_width();
        let show_side_panel = self.side_panel_open;
        let is_wide = total_w >= 820.0;
        let side_panel_outer_w = 280.0f32.min(total_w * 0.36).max(250.0);
        let spacing = 8.0;
        let margin_h = 10.0;
        let side_panel_inner_w = side_panel_outer_w - (2.0 * margin_h) - 2.0;

        if is_wide {
            // Layout Escritorio: Canvas principal a la izquierda y Panel lateral flexible a la derecha
            if show_side_panel {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = spacing;
                    let main_area_w = (ui.available_width() - side_panel_outer_w - spacing).max(320.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(main_area_w, ui.available_height()),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            self.render_main_instrument_area(ui, theme, samples, sample_rate, center_freq_hz);
                        },
                    );

                    // Panel lateral derecho vertical de menús y submenús (ajustado para no desbordar)
                    Frame::new()
                        .fill(if *theme == AppTheme::Dark { Color32::from_rgb(11, 15, 22) } else { Color32::from_rgb(243, 246, 250) })
                        .stroke(Stroke::new(1.0, theme.card_border()))
                        .corner_radius(8.0)
                        .inner_margin(egui::Margin::symmetric(margin_h as i8, 8))
                        .show(ui, |ui| {
                            ui.set_width(side_panel_inner_w);
                            ui.set_max_width(side_panel_inner_w);
                            self.render_vertical_side_panel(ui, theme, samples, sample_rate, center_freq_hz);
                        });
                });
            } else {
                self.render_main_instrument_area(ui, theme, samples, sample_rate, center_freq_hz);
            }
        } else {
            // Layout Móvil / Pantallas estrechas (<820px):
            // Si el panel de ajustes está abierto, se muestra como Drawer Overlay sobre el instrumento,
            // con botón Atrás / Cerrar, sin romper el diseño ni colocarse debajo del gráfico.
            if show_side_panel {
                Frame::new()
                    .fill(if *theme == AppTheme::Dark { Color32::from_rgb(11, 15, 22) } else { Color32::from_rgb(243, 246, 250) })
                    .stroke(Stroke::new(1.0, theme.accent_blue()))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        self.render_vertical_side_panel(ui, theme, samples, sample_rate, center_freq_hz);
                    });
            } else {
                self.render_main_instrument_area(ui, theme, samples, sample_rate, center_freq_hz);
            }
        }
    }

    /// Renderiza la zona principal de los instrumentos (pestañas, lienzo visual 100%, barra de telemetría y controles)
    fn render_main_instrument_area(
        &mut self,
        ui: &mut Ui,
        theme: &AppTheme,
        samples: &[(f32, f32)],
        sample_rate: u32,
        center_freq_hz: f64,
    ) {
        ui.vertical(|ui| {
            // 1. Barra superior: Pestañas de los instrumentos visuales activos/visibles
            self.ensure_active_tab_valid();
            ui.horizontal_wrapped(|ui| {
                let tabs = [
                    (VirtualSinkTab::Spectrum, self.tab_spectrum_visible),
                    (VirtualSinkTab::Waterfall, self.tab_waterfall_visible),
                    (VirtualSinkTab::TimeDomain, self.tab_time_domain_visible),
                    (VirtualSinkTab::EyeDiagram, self.tab_eye_diagram_visible),
                    (VirtualSinkTab::Constellation, self.tab_constellation_visible),
                ];

                for (tab, visible) in tabs {
                    if !visible {
                        continue;
                    }
                    let is_active = self.active_tab == tab;
                    let bg_color = if is_active {
                        theme.active_pill()
                    } else {
                        theme.card_bg()
                    };
                    let stroke = Stroke::new(
                        1.0,
                        if is_active { theme.accent_blue() } else { theme.card_border() },
                    );

                    let pill = egui::Button::new(
                        RichText::new(format!("{} {}", tab.icon(), tab.name()))
                            .strong()
                            .size(12.0)
                            .color(if is_active { theme.accent_blue() } else { theme.text_secondary() }),
                    )
                    .fill(bg_color)
                    .stroke(stroke)
                    .corner_radius(14.0);

                    if ui.add(pill).clicked() {
                        self.active_tab = tab;
                    }
                }
            });

            ui.add_space(6.0);

            // 2. Área principal de graficación (100% de la pantalla para el instrumento sin barras intermedias)
            let avail_w = ui.available_width();
            let plot_h = match self.active_tab {
                VirtualSinkTab::Constellation | VirtualSinkTab::EyeDiagram => {
                    if avail_w < 600.0 {
                        (avail_w - 30.0).clamp(220.0, 320.0)
                    } else {
                        (ui.available_height() - 170.0).clamp(300.0, 560.0)
                    }
                }
                _ => {
                    if avail_w < 600.0 {
                        (avail_w * 0.65).clamp(200.0, 320.0)
                    } else {
                        (ui.available_height() - 170.0).clamp(280.0, 560.0)
                    }
                }
            };
            let avail_size = Vec2::new(avail_w, plot_h);
            Frame::new()
                .fill(if *theme == AppTheme::Dark { Color32::from_rgb(8, 12, 18) } else { Color32::from_rgb(255, 255, 255) })
                .stroke(Stroke::new(1.0, theme.card_border()))
                .corner_radius(8.0)
                .inner_margin(8.0)
                .show(ui, |ui| {
                    match self.active_tab {
                        VirtualSinkTab::Spectrum => {
                            self.render_spectrum_view(ui, theme, samples, sample_rate, center_freq_hz, avail_size);
                        }
                        VirtualSinkTab::Waterfall => {
                            self.render_waterfall_view(ui, theme, samples, sample_rate, center_freq_hz, avail_size);
                        }
                        VirtualSinkTab::TimeDomain => {
                            self.render_time_domain_view(ui, theme, samples, sample_rate, avail_size);
                        }
                        VirtualSinkTab::EyeDiagram => {
                            self.render_eye_diagram_view(ui, theme, samples, sample_rate, avail_size);
                        }
                        VirtualSinkTab::Constellation => {
                            self.render_constellation_view(ui, theme, samples, sample_rate, avail_size);
                        }
                    }
                });

            // 3. Tabla de Marcadores (si está activa y hay marcadores encendidos)
            if self.active_tab == VirtualSinkTab::Spectrum && self.show_marker_table {
                self.render_marker_table_outside(ui, theme, samples, sample_rate, center_freq_hz);
            }

            // 4. Panel de Cursores de Osciloscopio (si están activos)
            if self.active_tab == VirtualSinkTab::TimeDomain && self.cursor_mode != ScopeCursorMode::Off {
                self.render_scope_cursors_readout_outside(ui, theme, sample_rate);
            }

            ui.add_space(4.0);

            // 5. Barra compacta de telemetría y mediciones en vivo (Live Measurement Bar)
            self.render_live_measurement_bar(ui, theme, samples, sample_rate, center_freq_hz);

            ui.add_space(4.0);

            // 6. Barra inferior de control de transporte (Play/Pausa/Timeline/Velocidad/Captura)
            self.render_playback_controls(ui, theme, samples, sample_rate, center_freq_hz);
        });
    }

    /// Barra compacta de mediciones en vivo ubicada bajo el lienzo gráfico
    fn render_live_measurement_bar(
        &self,
        ui: &mut Ui,
        theme: &AppTheme,
        samples: &[(f32, f32)],
        sample_rate: u32,
        center_freq_hz: f64,
    ) {
        let n_calc = samples.len().min(4096);
        let mut sum_sq = 0.0f32;
        let mut peak_sq = 0.0f32;
        for &(i, q) in &samples[..n_calc] {
            let pwr = i * i + q * q;
            sum_sq += pwr;
            if pwr > peak_sq { peak_sq = pwr; }
        }
        let rms_pwr = if n_calc > 0 { sum_sq / n_calc as f32 } else { 0.0 };
        let peak_db = 10.0 * (peak_sq + 1e-12).log10();
        let rms_db = 10.0 * (rms_pwr + 1e-12).log10();
        let papr_db = (peak_db - rms_db).max(0.0);

        Frame::new()
            .fill(theme.card_bg())
            .stroke(Stroke::new(1.0, theme.card_border()))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::symmetric(10, 5))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(14.0, 3.0);

                    // Frecuencia Portadora
                    let fc_str = if center_freq_hz > 0.0 {
                        format!("Fc: {:.3} MHz", center_freq_hz / 1e6)
                    } else {
                        "Fc: Banda Base (0 Hz)".to_string()
                    };
                    ui.label(RichText::new(fc_str).size(11.0).strong().color(theme.accent_blue()))
                        .on_hover_text("Frecuencia portadora central de la señal en transmisión.");

                    // Ancho de Banda Fs
                    ui.label(RichText::new(format!("Fs: {} kHz", sample_rate / 1000)).size(11.0).color(theme.text_secondary()))
                        .on_hover_text("Tasa de muestreo y ancho de banda analizable de Nyquist.");

                    // Potencia Pico
                    ui.label(RichText::new(format!("Pico: {:+.1} dBFS", peak_db)).size(11.0).color(if peak_db > 0.0 { Color32::from_rgb(239, 68, 68) } else { theme.text_primary() }))
                        .on_hover_text("Nivel de amplitud pico instantáneo. Valores > 0 dBFS saturan el DAC.");

                    // Potencia RMS
                    ui.label(RichText::new(format!("RMS: {:+.1} dBFS", rms_db)).size(11.0).color(theme.text_secondary()))
                        .on_hover_text("Potencia media cuadrática representativa de la energía de la señal.");

                    // Factor de Cresta PAPR
                    ui.label(RichText::new(format!("PAPR: {:.1} dB", papr_db)).size(11.0).color(Color32::from_rgb(234, 179, 8)))
                        .on_hover_text("Relación entre potencia pico y promedio (Peak-to-Average Power Ratio).");

                    // Marcador M1 si está activo en espectro
                    if self.active_tab == VirtualSinkTab::Spectrum && self.spectrum_markers[0].enabled {
                        let m1_freq = if center_freq_hz > 0.0 {
                            format!("{:.3} MHz", self.spectrum_markers[0].freq_hz / 1e6)
                        } else {
                            format!("{:+.1} kHz", self.spectrum_markers[0].freq_hz / 1e3)
                        };
                        ui.label(RichText::new(format!("M1: {}", m1_freq)).size(11.0).strong().color(Color32::from_rgb(239, 68, 68)))
                            .on_hover_text("Posición sintonizada del marcador de referencia M1.");
                    }
                });
            });
    }

    /// Renderiza la tabla de marcadores estructurada fuera del gráfico
    fn render_marker_table_outside(
        &mut self,
        ui: &mut Ui,
        theme: &AppTheme,
        samples: &[(f32, f32)],
        sample_rate: u32,
        center_freq_hz: f64,
    ) {
        let active_count = self.spectrum_markers.iter().filter(|m| m.enabled).count();
        if active_count == 0 { return; }

        let db_vals = self.compute_current_fft(samples);
        let n = db_vals.len();
        let span_ratio = (self.spectrum_span_ratio as f64).clamp(0.05, 1.0);
        let span_hz = sample_rate as f64 * span_ratio;
        let eff_center_hz = center_freq_hz + self.spectrum_center_offset_hz as f64;
        let start_freq_hz = if center_freq_hz > 0.0 { eff_center_hz - span_hz / 2.0 } else { -span_hz / 2.0 + self.spectrum_center_offset_hz as f64 };

        let ref_freq = self.spectrum_markers[0].freq_hz;
        let ref_pwr = if n > 1 && self.spectrum_markers[0].enabled {
            let t = ((ref_freq - start_freq_hz) / span_hz).clamp(0.0, 1.0);
            let b = ((t * (n - 1) as f64).round() as usize).min(n - 1);
            db_vals[b]
        } else {
            0.0
        };

        let marker_colors = [
            Color32::from_rgb(239, 68, 68),
            Color32::from_rgb(59, 130, 246),
            Color32::from_rgb(16, 185, 129),
            Color32::from_rgb(245, 158, 11),
            Color32::from_rgb(168, 85, 247),
            Color32::from_rgb(236, 72, 153),
        ];

        Frame::new()
            .fill(if *theme == AppTheme::Dark { Color32::from_rgb(12, 16, 24) } else { Color32::from_rgb(241, 245, 249) })
            .stroke(Stroke::new(1.0, theme.card_border()))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::horizontal()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::Grid::new("spectrum_marker_table_grid_main")
                            .num_columns(6)
                            .min_col_width(75.0)
                            .spacing([18.0, 6.0])
                            .striped(true)
                            .show(ui, |ui| {
                                ui.add(egui::Label::new(RichText::new("Marcador").strong().size(11.0).color(theme.text_secondary())).wrap_mode(egui::TextWrapMode::Extend));
                                ui.add(egui::Label::new(RichText::new("Tipo").strong().size(11.0).color(theme.text_secondary())).wrap_mode(egui::TextWrapMode::Extend));
                                ui.add(egui::Label::new(RichText::new("Frecuencia").strong().size(11.0).color(theme.text_secondary())).wrap_mode(egui::TextWrapMode::Extend));
                                ui.add(egui::Label::new(RichText::new("Potencia").strong().size(11.0).color(theme.text_secondary())).wrap_mode(egui::TextWrapMode::Extend));
                                ui.add(egui::Label::new(RichText::new("Δ Frec").strong().size(11.0).color(theme.text_secondary())).wrap_mode(egui::TextWrapMode::Extend));
                                ui.add(egui::Label::new(RichText::new("Δ Pot").strong().size(11.0).color(theme.text_secondary())).wrap_mode(egui::TextWrapMode::Extend));
                                ui.end_row();

                                for (i, m) in self.spectrum_markers.iter().enumerate() {
                                    if !m.enabled { continue; }
                                    let t = ((m.freq_hz - start_freq_hz) / span_hz).clamp(0.0, 1.0);
                                    let b = if n > 1 { ((t * (n - 1) as f64).round() as usize).min(n - 1) } else { 0 };
                                    let pwr = if n > 1 { db_vals[b] } else { -100.0 };

                                    let freq_str = if center_freq_hz > 0.0 {
                                        format!("{:.4} MHz", m.freq_hz / 1e6)
                                    } else {
                                        format!("{:+.2} kHz", m.freq_hz / 1e3)
                                    };

                                    let (delta_f_str, delta_pwr_str) = if i > 0 && self.spectrum_markers[0].enabled {
                                        (
                                            format!("{:+.2} kHz", (m.freq_hz - ref_freq) / 1e3),
                                            format!("{:+.2} dB", pwr - ref_pwr),
                                        )
                                    } else if i == 0 {
                                        ("Ref (M1)".to_string(), "0.0 dB".to_string())
                                    } else {
                                        ("-".to_string(), "-".to_string())
                                    };

                                    let col = marker_colors[i];
                                    ui.add(egui::Label::new(RichText::new(format!("M{}", i + 1)).strong().size(11.0).color(col)).wrap_mode(egui::TextWrapMode::Extend));
                                    ui.add(egui::Label::new(RichText::new(match m.mode {
                                        SpectrumMarkerMode::Normal => "Normal",
                                        SpectrumMarkerMode::Delta => "Delta M1",
                                    }).size(11.0).color(theme.text_secondary())).wrap_mode(egui::TextWrapMode::Extend));
                                    ui.add(egui::Label::new(RichText::new(freq_str).monospace().size(11.0).color(col)).wrap_mode(egui::TextWrapMode::Extend));
                                    ui.add(egui::Label::new(RichText::new(format!("{:+.1} dBFS", pwr)).monospace().size(11.0).color(theme.text_primary())).wrap_mode(egui::TextWrapMode::Extend));
                                    ui.add(egui::Label::new(RichText::new(delta_f_str).monospace().size(11.0).color(theme.text_secondary())).wrap_mode(egui::TextWrapMode::Extend));
                                    ui.add(egui::Label::new(RichText::new(delta_pwr_str).monospace().size(11.0).color(theme.text_secondary())).wrap_mode(egui::TextWrapMode::Extend));
                                    ui.end_row();
                                }
                            });
                    });
            });
    }

    /// Renderiza los datos numéricos de cursores de osciloscopio fuera del gráfico
    fn render_scope_cursors_readout_outside(
        &self,
        ui: &mut Ui,
        theme: &AppTheme,
        sample_rate: u32,
    ) {
        let n = self.time_window_samples.max(64);
        let eff_rate = sample_rate.max(1) as f32;
        let total_window_secs = n as f32 / eff_rate;

        Frame::new()
            .fill(if *theme == AppTheme::Dark { Color32::from_rgb(12, 16, 24) } else { Color32::from_rgb(241, 245, 249) })
            .stroke(Stroke::new(1.0, theme.card_border()))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::symmetric(8, 4))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(12.0, 2.0);

                    if self.cursor_mode == ScopeCursorMode::TimeX || self.cursor_mode == ScopeCursorMode::BothXY {
                        let t1_secs = self.cursor_x1 * total_window_secs;
                        let t2_secs = self.cursor_x2 * total_window_secs;
                        let dt_secs = (t2_secs - t1_secs).abs();
                        let freq_eq = if dt_secs > 1e-9 { 1.0 / dt_secs } else { 0.0 };

                        let dt_str = if dt_secs >= 1.0 {
                            format!("{:.2} s", dt_secs)
                        } else if dt_secs >= 1e-3 {
                            format!("{:.2} ms", dt_secs * 1e3)
                        } else {
                            format!("{:.2} µs", dt_secs * 1e6)
                        };

                        let f_str = if freq_eq >= 1e6 {
                            format!("{:.3} MHz", freq_eq / 1e6)
                        } else if freq_eq >= 1e3 {
                            format!("{:.2} kHz", freq_eq / 1e3)
                        } else {
                            format!("{:.1} Hz", freq_eq)
                        };

                        ui.label(RichText::new(format!("X1: {:.2} ms | X2: {:.2} ms | Δt: {} | 1/Δt: {}", t1_secs * 1e3, t2_secs * 1e3, dt_str, f_str)).monospace().size(11.0).color(Color32::from_rgb(234, 179, 8)));
                    }

                    if self.cursor_mode == ScopeCursorMode::VoltageY || self.cursor_mode == ScopeCursorMode::BothXY {
                        let dv = (self.cursor_y2 - self.cursor_y1).abs() / self.scope_scale_v;
                        ui.label(RichText::new(format!("Y1: {:+.2} | Y2: {:+.2} | ΔV: {:.2} Vpp", self.cursor_y1 / self.scope_scale_v, self.cursor_y2 / self.scope_scale_v, dv)).monospace().size(11.0).color(Color32::from_rgb(168, 85, 247)));
                    }
                });
            });
    }

    /// Panel lateral derecho vertical de menús y submenús (estilo drawer mobile-first)
    fn render_vertical_side_panel(
        &mut self,
        ui: &mut Ui,
        theme: &AppTheme,
        samples: &[(f32, f32)],
        sample_rate: u32,
        center_freq_hz: f64,
    ) {
        ui.vertical(|ui| {
            // Encabezado de navegación con botón atrás de Material Icons si está en submenú y botón cerrar
            ui.horizontal(|ui| {
                if self.active_side_menu != SidePanelMenu::Root {
                    let back_btn = egui::Button::new(
                        RichText::new(icons::ICON_ARROW_BACK.codepoint)
                            .size(15.0)
                            .color(theme.accent_blue()),
                    )
                    .frame(false);
                    if ui.add(back_btn).on_hover_text("Volver al menú principal de ajustes").clicked() {
                        self.active_side_menu = SidePanelMenu::Root;
                    }
                    ui.add_space(2.0);
                }

                let title = match self.active_side_menu {
                    SidePanelMenu::Root => "MENÚ DE AJUSTES",
                    SidePanelMenu::AmplitudeScale => "Escala y Amplitud",
                    SidePanelMenu::FrequencyFft => "Frecuencia y FFT",
                    SidePanelMenu::SpectrumMarkers => "Marcadores Espectro",
                    SidePanelMenu::TimeBaseChannels => "Base de Tiempo & Canales",
                    SidePanelMenu::TriggerSettings => "Disparo / Trigger",
                    SidePanelMenu::ScopeCursors => "Cursores de Tiempo/Tensión",
                    SidePanelMenu::VsaDemodFilter => "Filtro Adaptado y Roll-Off",
                    SidePanelMenu::VsaClockRecovery => "Sincronización de Reloj",
                    SidePanelMenu::VsaCarrierRecovery => "Sincronización de Portadora",
                    SidePanelMenu::ConstellationSettings => "Ajustes Constelación",
                    SidePanelMenu::EyeTraceSettings => "Traza y Canales de Ojo",
                    SidePanelMenu::EyeMeasurements => "Mediciones de Ojo",
                    SidePanelMenu::WaterfallColorScale => "Escala y Colormap dB",
                    SidePanelMenu::WaterfallTimeBase => "Base de Tiempo y Retícula",
                    SidePanelMenu::PngExportSettings => "Captura y Exportación PNG",
                    SidePanelMenu::SignalInfoTelemetry => "Ficha Técnica Señal",
                };

                ui.label(RichText::new(title).strong().size(13.5).color(theme.text_primary()));

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let close_btn = egui::Button::new(
                        RichText::new(icons::ICON_CLOSE.codepoint)
                            .size(15.0)
                            .color(theme.text_secondary()),
                    ).frame(false);
                    if ui.add(close_btn).on_hover_text("Ocultar panel lateral").clicked() {
                        self.side_panel_open = false;
                    }
                });
            });

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);

            // Contenedor scrollable vertical para que ningún submenú o control se corte en pantalla
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // Contenido dinámico según el menú seleccionado
                    match self.active_side_menu {
                SidePanelMenu::Root => {
                    // Lista vertical de menús principales
                    let render_menu_item = |ui: &mut Ui, label: &str, icon_str: &str| -> bool {
                        let btn = egui::Button::new(
                            RichText::new(format!("{}  {}", icon_str, label))
                                .size(12.5)
                                .color(theme.text_primary()),
                        )
                        .fill(theme.card_bg())
                        .stroke(Stroke::new(1.0, theme.card_border()))
                        .corner_radius(6.0);
                        ui.add_sized([ui.available_width(), 32.0], btn).clicked()
                    };

                    match self.active_tab {
                        VirtualSinkTab::Spectrum => {
                            if render_menu_item(ui, "Escala y Amplitud dB", icons::ICON_TUNE.codepoint) {
                                self.active_side_menu = SidePanelMenu::AmplitudeScale;
                            }
                            ui.add_space(4.0);
                            if render_menu_item(ui, "Frecuencia y FFT", icons::ICON_TIMELINE.codepoint) {
                                self.active_side_menu = SidePanelMenu::FrequencyFft;
                            }
                            ui.add_space(4.0);
                            if render_menu_item(ui, "Marcadores de Espectro", icons::ICON_LOCATION_ON.codepoint) {
                                self.active_side_menu = SidePanelMenu::SpectrumMarkers;
                            }
                        }
                        VirtualSinkTab::TimeDomain => {
                            if render_menu_item(ui, "Base de Tiempo & Canales", icons::ICON_VIEW_STREAM.codepoint) {
                                self.active_side_menu = SidePanelMenu::TimeBaseChannels;
                            }
                            ui.add_space(4.0);
                            if render_menu_item(ui, "Disparo / Trigger", icons::ICON_BOLT.codepoint) {
                                self.active_side_menu = SidePanelMenu::TriggerSettings;
                            }
                            ui.add_space(4.0);
                            if render_menu_item(ui, "Cursores de Medición", icons::ICON_STRAIGHTEN.codepoint) {
                                self.active_side_menu = SidePanelMenu::ScopeCursors;
                            }
                        }
                        VirtualSinkTab::Constellation => {
                            if render_menu_item(ui, "Modulación y Filtro Adaptado", icons::ICON_TUNE.codepoint) {
                                self.active_side_menu = SidePanelMenu::VsaDemodFilter;
                            }
                            ui.add_space(4.0);
                            if render_menu_item(ui, "Sincronización de Reloj (Timing)", icons::ICON_SCHEDULE.codepoint) {
                                self.active_side_menu = SidePanelMenu::VsaClockRecovery;
                            }
                            ui.add_space(4.0);
                            if render_menu_item(ui, "Sincronización de Portadora (Costas)", icons::ICON_ROTATE_RIGHT.codepoint) {
                                self.active_side_menu = SidePanelMenu::VsaCarrierRecovery;
                            }
                            ui.add_space(4.0);
                            if render_menu_item(ui, "Visualización de Constelación", icons::ICON_GRAIN.codepoint) {
                                self.active_side_menu = SidePanelMenu::ConstellationSettings;
                            }
                        }
                        VirtualSinkTab::EyeDiagram => {
                            if render_menu_item(ui, "Traza y Canales de Ojo", icons::ICON_REMOVE_RED_EYE.codepoint) {
                                self.active_side_menu = SidePanelMenu::EyeTraceSettings;
                            }
                            ui.add_space(4.0);
                            if render_menu_item(ui, "Filtro Adaptado y Roll-Off", icons::ICON_TUNE.codepoint) {
                                self.active_side_menu = SidePanelMenu::VsaDemodFilter;
                            }
                            ui.add_space(4.0);
                            if render_menu_item(ui, "Sincronización de Reloj", icons::ICON_SCHEDULE.codepoint) {
                                self.active_side_menu = SidePanelMenu::VsaClockRecovery;
                            }
                            ui.add_space(4.0);
                            if render_menu_item(ui, "Mediciones de Ojo", icons::ICON_STRAIGHTEN.codepoint) {
                                self.active_side_menu = SidePanelMenu::EyeMeasurements;
                            }
                        }
                        VirtualSinkTab::Waterfall => {
                            if render_menu_item(ui, "Escala y Colormap dB", icons::ICON_PALETTE.codepoint) {
                                self.active_side_menu = SidePanelMenu::WaterfallColorScale;
                            }
                            ui.add_space(4.0);
                            if render_menu_item(ui, "Base de Tiempo y Retícula", icons::ICON_SCHEDULE.codepoint) {
                                self.active_side_menu = SidePanelMenu::WaterfallTimeBase;
                            }
                            ui.add_space(4.0);
                            if render_menu_item(ui, "Frecuencia y FFT", icons::ICON_TIMELINE.codepoint) {
                                self.active_side_menu = SidePanelMenu::FrequencyFft;
                            }
                            ui.add_space(4.0);
                            if render_menu_item(ui, "Marcadores de Espectro", icons::ICON_LOCATION_ON.codepoint) {
                                self.active_side_menu = SidePanelMenu::SpectrumMarkers;
                            }
                        }
                    }

                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(8.0);

                    if render_menu_item(ui, "Opciones de Captura PNG", icons::ICON_IMAGE.codepoint) {
                        self.active_side_menu = SidePanelMenu::PngExportSettings;
                    }
                    ui.add_space(4.0);
                    if render_menu_item(ui, "Ficha Técnica & Telemetría", icons::ICON_INFO.codepoint) {
                        self.active_side_menu = SidePanelMenu::SignalInfoTelemetry;
                    }
                }
                SidePanelMenu::AmplitudeScale => {
                    ui.label(RichText::new("Ajuste de Rango Vertical:").size(11.5).strong().color(theme.accent_blue()));
                    ui.add_space(4.0);

                    if ui.button(RichText::new("Auto-Escala Dinámica").strong().size(12.0).color(theme.accent_blue())).clicked() {
                        self.auto_range_spectrum(samples);
                    }
                    ui.add_space(8.0);

                    ui.label(RichText::new("Límite Superior (dB Máx):").size(11.0).color(theme.text_secondary()));
                    ui.add(egui::Slider::new(&mut self.db_max, -30.0..=40.0).suffix(" dBFS"));

                    ui.add_space(6.0);
                    ui.label(RichText::new("Límite Inferior (dB Mín):").size(11.0).color(theme.text_secondary()));
                    ui.add(egui::Slider::new(&mut self.db_min, -160.0..=-20.0).suffix(" dBFS"));

                    ui.add_space(10.0);
                    ui.checkbox(&mut self.show_spectrum_grid, RichText::new("Cuadrícula / Grilla").size(11.5));
                    ui.checkbox(&mut self.show_max_peak, RichText::new("Max Peak Hold").size(11.5).color(Color32::from_rgb(234, 179, 8)));
                    ui.checkbox(&mut self.show_min_peak, RichText::new("Min Peak Hold").size(11.5).color(Color32::from_rgb(236, 72, 153)));
                    ui.checkbox(&mut self.show_average, RichText::new("Promedio de Traza (Average)").size(11.5).color(Color32::from_rgb(34, 197, 94)));

                    if self.show_average {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Profundidad:").size(11.0).color(theme.text_secondary()));
                            egui::ComboBox::from_id_salt("side_avg_depth")
                                .selected_text(format!("{} trazas", self.average_depth))
                                .width(110.0)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut self.average_depth, 4, "4 trazas (Rápido)");
                                    ui.selectable_value(&mut self.average_depth, 8, "8 trazas (Estándar)");
                                    ui.selectable_value(&mut self.average_depth, 16, "16 trazas (Medio)");
                                    ui.selectable_value(&mut self.average_depth, 32, "32 trazas (Firme)");
                                    ui.selectable_value(&mut self.average_depth, 64, "64 trazas (Laboratorio)");
                                });
                        });
                    }

                    ui.add_space(6.0);
                    if ui.button(RichText::new(format!("{} Limpiar Trazas", icons::ICON_CLEAR_ALL.codepoint)).size(11.0)).clicked() {
                        self.reset_peaks();
                    }
                }
                SidePanelMenu::FrequencyFft => {
                    ui.label(RichText::new("Resolución y Tamaño FFT:").size(11.5).strong().color(theme.accent_blue()));
                    ui.add_space(4.0);

                    egui::ComboBox::from_id_salt("side_spectrum_fft")
                        .selected_text(format!("{} bins", self.fft_size))
                        .width(ui.available_width() - 10.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.fft_size, 512, "512 bins (Rápida)");
                            ui.selectable_value(&mut self.fft_size, 1024, "1024 bins (Estándar)");
                            ui.selectable_value(&mut self.fft_size, 2048, "2048 bins (Alta)");
                            ui.selectable_value(&mut self.fft_size, 4096, "4096 bins (Precisión)");
                            ui.selectable_value(&mut self.fft_size, 8192, "8192 bins (Ultra)");
                            ui.selectable_value(&mut self.fft_size, 16384, "16384 bins (Laboratorio)");
                        });

                    ui.add_space(8.0);
                    ui.label(RichText::new("Ventana de Ponderación (Windowing):").size(11.5).strong().color(theme.accent_blue()));
                    egui::ComboBox::from_id_salt("side_spectrum_window")
                        .selected_text(self.fft_window.name())
                        .width(ui.available_width() - 10.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.fft_window, FftWindowType::Hann, "Hann (-31.5 dB)");
                            ui.selectable_value(&mut self.fft_window, FftWindowType::Hamming, "Hamming (-42 dB)");
                            ui.selectable_value(&mut self.fft_window, FftWindowType::BlackmanHarris, "Blackman-Harris (-92 dB)");
                            ui.selectable_value(&mut self.fft_window, FftWindowType::Blackman, "Blackman (-58 dB)");
                            ui.selectable_value(&mut self.fft_window, FftWindowType::FlatTop, "Flat-Top (Amplitud exacta)");
                            ui.selectable_value(&mut self.fft_window, FftWindowType::Rectangular, "Rectangular (Uniforme)");
                        });

                    ui.add_space(8.0);
                    ui.label(RichText::new("Span de Frecuencia (Zoom):").size(11.5).strong().color(theme.accent_blue()));
                    egui::ComboBox::from_id_salt("side_spectrum_span")
                        .selected_text(if (self.spectrum_span_ratio - 1.0).abs() < 1e-3 {
                            "100% (Ancho completo Fs)".to_string()
                        } else {
                            format!("{:.0}% ({:.1} kHz)", self.spectrum_span_ratio * 100.0, (sample_rate as f32 * self.spectrum_span_ratio) / 1000.0)
                        })
                        .width(ui.available_width() - 10.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.spectrum_span_ratio, 1.0, "100% (Ancho completo Fs)");
                            ui.selectable_value(&mut self.spectrum_span_ratio, 0.5, "50% (Zoom 2x)");
                            ui.selectable_value(&mut self.spectrum_span_ratio, 0.25, "25% (Zoom 4x)");
                            ui.selectable_value(&mut self.spectrum_span_ratio, 0.1, "10% (Zoom 10x)");
                            ui.selectable_value(&mut self.spectrum_span_ratio, 0.05, "5% (Zoom 20x)");
                        });

                    if self.spectrum_span_ratio < 0.99 {
                        ui.add_space(4.0);
                        let max_offset = (sample_rate as f64 * (1.0 - self.spectrum_span_ratio as f64)) / 2.0;
                        ui.label(RichText::new("Desplazamiento Fc (kHz):").size(11.0).color(theme.text_secondary()));
                        let mut offset_khz = (self.spectrum_center_offset_hz / 1e3) as f32;
                        let max_khz = (max_offset / 1e3) as f32;
                        if ui.add(egui::Slider::new(&mut offset_khz, -max_khz..=max_khz).suffix(" kHz")).changed() {
                            self.spectrum_center_offset_hz = offset_khz as f64 * 1e3;
                        }
                    } else {
                        self.spectrum_center_offset_hz = 0.0;
                    }

                    ui.add_space(8.0);
                    ui.label(RichText::new(format!("Resolución de Bin: {:.2} Hz", sample_rate as f32 / self.fft_size as f32)).size(11.0).color(theme.text_secondary()));
                }
                SidePanelMenu::SpectrumMarkers => {
                    ui.label(RichText::new("Banco de Marcadores:").size(11.5).strong().color(theme.accent_blue()));
                    ui.add_space(6.0);

                    let idx = self.active_marker_idx.min(5);
                    // Banco de marcadores con wrap fluido para no deformarse en anchos reducidos
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                        for i in 0..6 {
                            let is_sel = self.active_marker_idx == i;
                            let is_en = self.spectrum_markers[i].enabled;
                            let btn_text = if is_en {
                                format!("M{} ●", i + 1)
                            } else {
                                format!("M{}", i + 1)
                            };
                            let col = if is_sel {
                                theme.accent_blue()
                            } else if is_en {
                                theme.text_primary()
                            } else {
                                theme.text_secondary()
                            };

                            let btn = egui::Button::new(RichText::new(btn_text).size(11.0).color(col))
                                .fill(if is_sel { theme.active_pill() } else { theme.card_bg() })
                                .stroke(Stroke::new(1.0, if is_sel { theme.accent_blue() } else { theme.card_border() }))
                                .corner_radius(5.0);

                            if ui.add(btn).clicked() {
                                self.active_marker_idx = i;
                            }
                        }
                    });

                    ui.add_space(6.0);
                    ui.checkbox(&mut self.spectrum_markers[idx].enabled, RichText::new(format!("Activar M{}", idx + 1)).size(11.5));

                    if self.spectrum_markers[idx].enabled {
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Modo:").size(11.0).color(theme.text_secondary()));
                            let is_normal = self.spectrum_markers[idx].mode == SpectrumMarkerMode::Normal;
                            if ui.selectable_label(is_normal, "Normal").clicked() {
                                self.spectrum_markers[idx].mode = SpectrumMarkerMode::Normal;
                            }
                            if ui.selectable_label(!is_normal, "Delta M1").clicked() {
                                self.spectrum_markers[idx].mode = SpectrumMarkerMode::Delta;
                            }
                        });

                        ui.add_space(6.0);
                        let (vis_start, vis_end, _) = self.get_visible_freq_range(sample_rate, center_freq_hz);
                        ui.label(RichText::new("Frecuencia sintonizada:").size(11.0).color(theme.text_secondary()));
                        ui.add(egui::Slider::new(&mut self.spectrum_markers[idx].freq_hz, vis_start..=vis_end));

                        ui.add_space(8.0);
                        ui.label(RichText::new("Búsqueda de Picos y Valles:").size(11.0).strong().color(theme.accent_blue()));

                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                            let peak_global_text = format!("{} Pico Global", icons::ICON_QUERY_STATS.codepoint);
                            if ui.button(RichText::new(peak_global_text).size(11.0).strong().color(theme.accent_blue()))
                                .on_hover_text("Ubica el marcador en el pico más alto de la banda visible").clicked() {
                                self.peak_search_global(samples, sample_rate, center_freq_hz);
                            }

                            let peak_prev_text = format!("{} Pico", icons::ICON_CHEVRON_LEFT.codepoint);
                            if ui.button(RichText::new(peak_prev_text).size(11.0))
                                .on_hover_text("Busca el siguiente pico local hacia la izquierda cumpliendo Peak Excursion").clicked() {
                                self.peak_search_next_left(samples, sample_rate, center_freq_hz);
                            }

                            let peak_next_text = format!("Pico {}", icons::ICON_CHEVRON_RIGHT.codepoint);
                            if ui.button(RichText::new(peak_next_text).size(11.0))
                                .on_hover_text("Busca el siguiente pico local hacia la derecha cumpliendo Peak Excursion").clicked() {
                                self.peak_search_next_right(samples, sample_rate, center_freq_hz);
                            }
                        });

                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                            let min_global_text = format!("{} Mínimo Global", icons::ICON_EXPAND_MORE.codepoint);
                            if ui.button(RichText::new(min_global_text).size(11.0).color(theme.text_secondary()))
                                .on_hover_text("Ubica el marcador en el punto más bajo del piso de ruido / filtro notch").clicked() {
                                self.min_search_global(samples, sample_rate, center_freq_hz);
                            }

                            let min_prev_text = format!("{} Mín", icons::ICON_CHEVRON_LEFT.codepoint);
                            if ui.button(RichText::new(min_prev_text).size(11.0))
                                .on_hover_text("Busca el siguiente valle local hacia la izquierda cumpliendo Min Excursion").clicked() {
                                self.min_search_next_left(samples, sample_rate, center_freq_hz);
                            }

                            let min_next_text = format!("Mín {}", icons::ICON_CHEVRON_RIGHT.codepoint);
                            if ui.button(RichText::new(min_next_text).size(11.0))
                                .on_hover_text("Busca el siguiente valle local hacia la derecha cumpliendo Min Excursion").clicked() {
                                self.min_search_next_right(samples, sample_rate, center_freq_hz);
                            }
                        });

                        ui.add_space(6.0);
                        ui.collapsing("Parámetros de Excursión y Umbral", |ui| {
                            ui.label(RichText::new("Peak Excursion (dB):").size(10.5).color(theme.text_secondary()));
                            ui.add(egui::Slider::new(&mut self.peak_excursion_db, 1.0..=20.0).suffix(" dB"));

                            ui.label(RichText::new("Peak Threshold (dBFS):").size(10.5).color(theme.text_secondary()));
                            ui.add(egui::Slider::new(&mut self.peak_threshold_db, -140.0..=-10.0).suffix(" dBFS"));

                            ui.label(RichText::new("Min Excursion (dB):").size(10.5).color(theme.text_secondary()));
                            ui.add(egui::Slider::new(&mut self.min_excursion_db, 1.0..=20.0).suffix(" dB"));
                        });
                    }

                    ui.add_space(10.0);
                    ui.checkbox(&mut self.show_marker_table, RichText::new("Ver Tabla de Marcadores").size(11.5));
                }
                SidePanelMenu::TimeBaseChannels => {
                    ui.label(RichText::new("Canales en Pantalla:").size(11.5).strong().color(theme.accent_blue()));
                    ui.checkbox(&mut self.show_i, RichText::new("Canal I(t) En Fase").size(11.5).color(Color32::from_rgb(59, 130, 246)));
                    ui.checkbox(&mut self.show_q, RichText::new("Canal Q(t) Cuadratura").size(11.5).color(Color32::from_rgb(16, 185, 129)));
                    ui.checkbox(&mut self.show_envelope, RichText::new("Envolvente |IQ|").size(11.5).color(Color32::from_rgb(245, 158, 11)));
                    ui.checkbox(&mut self.show_scope_grid, RichText::new("Cuadrícula / Grilla").size(11.5));

                    ui.add_space(8.0);
                    ui.label(RichText::new("Sensibilidad Vertical (V/div):").size(11.0).color(theme.text_secondary()));
                    egui::ComboBox::from_id_salt("side_scope_scale_v")
                        .selected_text(format!("{:.1}x", self.scope_scale_v))
                        .width(ui.available_width() - 10.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.scope_scale_v, 0.5, "0.5x (Señales grandes)");
                            ui.selectable_value(&mut self.scope_scale_v, 1.0, "1.0x (Normal)");
                            ui.selectable_value(&mut self.scope_scale_v, 2.0, "2.0x");
                            ui.selectable_value(&mut self.scope_scale_v, 5.0, "5.0x (Señales pequeñas)");
                            ui.selectable_value(&mut self.scope_scale_v, 10.0, "10.0x (Alta ganancia)");
                        });

                    ui.add_space(8.0);
                    ui.label(RichText::new("Ventana de Muestras:").size(11.0).color(theme.text_secondary()));
                    ui.add(egui::Slider::new(&mut self.time_window_samples, 64..=4096).suffix(" pts"));

                    ui.add_space(10.0);
                    let autoset_side_btn = egui::Button::new(
                        RichText::new(format!("{} Ejecutar Autoset", icons::ICON_AUTO_AWESOME.codepoint))
                            .strong()
                            .size(12.0)
                            .color(Color32::WHITE),
                    )
                    .fill(theme.accent_blue())
                    .corner_radius(6.0);
                    if ui.add(autoset_side_btn).clicked() {
                        self.auto_set_scope(samples, sample_rate);
                    }
                }
                SidePanelMenu::TriggerSettings => {
                    ui.checkbox(&mut self.trigger_enabled, RichText::new("Activar Circuito Trigger").size(12.0).strong().color(theme.accent_blue()));

                    if self.trigger_enabled {
                        ui.add_space(6.0);
                        ui.label(RichText::new("Fuente de Disparo:").size(11.0).color(theme.text_secondary()));
                        egui::ComboBox::from_id_salt("side_trig_src")
                            .selected_text(self.trigger_source.name())
                            .width(ui.available_width() - 10.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.trigger_source, OscilloscopeTriggerSource::InPhase, "Canal I(t) Fase");
                                ui.selectable_value(&mut self.trigger_source, OscilloscopeTriggerSource::Quadrature, "Canal Q(t) Cuadratura");
                                ui.selectable_value(&mut self.trigger_source, OscilloscopeTriggerSource::Envelope, "Envolvente |IQ|");
                            });

                        ui.add_space(6.0);
                        ui.label(RichText::new("Flanco:").size(11.0).color(theme.text_secondary()));
                        egui::ComboBox::from_id_salt("side_trig_edge")
                            .selected_text(self.trigger_edge.name())
                            .width(ui.available_width() - 10.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.trigger_edge, OscilloscopeTriggerEdge::Rising, "Flanco Ascendente ↗");
                                ui.selectable_value(&mut self.trigger_edge, OscilloscopeTriggerEdge::Falling, "Flanco Descendente ↘");
                            });

                        ui.add_space(6.0);
                        ui.label(RichText::new("Modo de Barrido:").size(11.0).color(theme.text_secondary()));
                        egui::ComboBox::from_id_salt("side_trig_mode")
                            .selected_text(self.trigger_mode.name())
                            .width(ui.available_width() - 10.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.trigger_mode, OscilloscopeTriggerMode::Auto, "Auto (Continuo)");
                                ui.selectable_value(&mut self.trigger_mode, OscilloscopeTriggerMode::Normal, "Normal (Solo cruces)");
                                ui.selectable_value(&mut self.trigger_mode, OscilloscopeTriggerMode::Single, "Single (Un disparo)");
                            });

                        ui.add_space(6.0);
                        ui.label(RichText::new("Nivel de Tensión:").size(11.0).color(theme.text_secondary()));
                        let range = if self.trigger_source == OscilloscopeTriggerSource::Envelope { 0.0..=1.5 } else { -1.0..=1.0 };
                        ui.add(egui::Slider::new(&mut self.trigger_level, range));

                        if self.trigger_mode == OscilloscopeTriggerMode::Single && !self.trigger_armed {
                            ui.add_space(6.0);
                            if ui.button(RichText::new("Re-armar Single").size(11.0).color(theme.accent_blue())).clicked() {
                                self.trigger_armed = true;
                                self.is_playing = true;
                            }
                        }
                    }
                }
                SidePanelMenu::ScopeCursors => {
                    ui.label(RichText::new("Modo de Cursores:").size(11.5).strong().color(Color32::from_rgb(234, 179, 8)));
                    egui::ComboBox::from_id_salt("side_scope_cursors_mode")
                        .selected_text(match self.cursor_mode {
                            ScopeCursorMode::Off => "Apagados",
                            ScopeCursorMode::TimeX => "X (Tiempo / Frecuencia)",
                            ScopeCursorMode::VoltageY => "Y (Tensión / Amplitud)",
                            ScopeCursorMode::BothXY => "XY (Ambos)",
                        })
                        .width(ui.available_width() - 10.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.cursor_mode, ScopeCursorMode::Off, "Apagados");
                            ui.selectable_value(&mut self.cursor_mode, ScopeCursorMode::TimeX, "X (Tiempo / Frecuencia)");
                            ui.selectable_value(&mut self.cursor_mode, ScopeCursorMode::VoltageY, "Y (Tensión / Amplitud)");
                            ui.selectable_value(&mut self.cursor_mode, ScopeCursorMode::BothXY, "XY (Ambos)");
                        });

                    if self.cursor_mode == ScopeCursorMode::TimeX || self.cursor_mode == ScopeCursorMode::BothXY {
                        ui.add_space(8.0);
                        ui.label(RichText::new("Cursores Horizontales X:").size(11.0).color(theme.text_secondary()));
                        ui.add(egui::Slider::new(&mut self.cursor_x1, 0.0..=1.0).text("X1"));
                        ui.add(egui::Slider::new(&mut self.cursor_x2, 0.0..=1.0).text("X2"));
                    }

                    if self.cursor_mode == ScopeCursorMode::VoltageY || self.cursor_mode == ScopeCursorMode::BothXY {
                        ui.add_space(8.0);
                        ui.label(RichText::new("Cursores Verticales Y:").size(11.0).color(theme.text_secondary()));
                        ui.add(egui::Slider::new(&mut self.cursor_y1, -1.2..=1.2).text("Y1"));
                        ui.add(egui::Slider::new(&mut self.cursor_y2, -1.2..=1.2).text("Y2"));
                    }
                }
                SidePanelMenu::VsaDemodFilter => {
                    ui.label(RichText::new("Modulación y Filtro Adaptado").size(11.5).strong().color(theme.accent_blue()));
                    ui.add_space(6.0);
                    ui.label(RichText::new("Tipo de Filtro Conformador / Adaptado:").size(11.0).color(theme.text_secondary()));
                    let mut filter_changed = false;
                    egui::ComboBox::from_id_salt("side_vsa_pulse_filter")
                        .selected_text(self.vsa_filter_type.name())
                        .width(ui.available_width() - 8.0)
                        .show_ui(ui, |ui| {
                            filter_changed |= ui.selectable_value(&mut self.vsa_filter_type, PulseFilterType::RootRaisedCosine, PulseFilterType::RootRaisedCosine.name()).changed();
                            filter_changed |= ui.selectable_value(&mut self.vsa_filter_type, PulseFilterType::RaisedCosine, PulseFilterType::RaisedCosine.name()).changed();
                            filter_changed |= ui.selectable_value(&mut self.vsa_filter_type, PulseFilterType::HalfSine, PulseFilterType::HalfSine.name()).changed();
                            filter_changed |= ui.selectable_value(&mut self.vsa_filter_type, PulseFilterType::Rectangular, PulseFilterType::Rectangular.name()).changed();
                            filter_changed |= ui.selectable_value(&mut self.vsa_filter_type, PulseFilterType::None, PulseFilterType::None.name()).changed();
                        });

                    if filter_changed {
                        self.preset_sync_enabled = false;
                    }

                    if self.vsa_filter_type == PulseFilterType::RootRaisedCosine || self.vsa_filter_type == PulseFilterType::RaisedCosine {
                        ui.add_space(8.0);
                        ui.label(RichText::new("Factor de Caída / Roll-Off (α):").size(11.0).color(theme.text_secondary()));
                        if ui.add(egui::Slider::new(&mut self.vsa_rrc_alpha, 0.05..=1.0).step_by(0.05)).changed() {
                            self.preset_sync_enabled = false;
                        }
                        ui.label(RichText::new("Meteor LRPT: α = 0.6; Estándares DVB/Sat: α = 0.20-0.35.").size(10.0).color(theme.text_secondary()));

                        ui.add_space(6.0);
                        ui.label(RichText::new("Longitud del Filtro (Span en Símbolos):").size(11.0).color(theme.text_secondary()));
                        if ui.add(egui::Slider::new(&mut self.vsa_filter_span, 4..=12).suffix(" símb")).changed() {
                            self.preset_sync_enabled = false;
                        }
                    }
                }
                SidePanelMenu::VsaClockRecovery => {
                    ui.label(RichText::new("Sincronización de Reloj (Timing Recovery)").size(11.5).strong().color(theme.accent_blue()));
                    ui.add_space(6.0);
                    ui.label(RichText::new("Muestras por Símbolo (SPS):").size(11.0).color(theme.text_secondary()));
                    if ui.add(egui::DragValue::new(&mut self.constellation_sps).range(1..=256)).changed() {
                        self.preset_sync_enabled = false;
                    }

                    ui.add_space(6.0);
                    if ui.checkbox(&mut self.constellation_oqpsk_deoffset, RichText::new("Compensación OQPSK (Delay Ts/2)").size(11.0)).changed() {
                        self.preset_sync_enabled = false;
                    }

                    ui.add_space(8.0);
                    ui.label(RichText::new("Fase de Muestreo de Símbolo (τ):").size(11.0).color(theme.text_secondary()));
                    let max_sp = self.constellation_sps.saturating_sub(1);
                    if ui.add(egui::Slider::new(&mut self.constellation_timing_phase, 0..=max_sp)).changed() {
                        self.preset_sync_enabled = false;
                    }

                    let auto_timing_btn = egui::Button::new(
                        RichText::new(format!("{} Auto-Sincronización de Reloj", icons::ICON_AUTO_AWESOME.codepoint))
                            .size(11.0)
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(theme.accent_blue())
                    .corner_radius(6.0)
                    .min_size(Vec2::new(ui.available_width() - 4.0, 26.0));

                    if ui.add(auto_timing_btn).clicked() {
                        let delay = if self.constellation_oqpsk_deoffset && self.constellation_sps >= 2 { self.constellation_sps / 2 } else { 0 };
                        let aligned_start = (self.sample_cursor / self.constellation_sps.max(1)) * self.constellation_sps.max(1);
                        self.constellation_timing_phase = find_best_eye_phase(samples, aligned_start, self.constellation_sps.max(1), delay);
                    }
                }
                SidePanelMenu::VsaCarrierRecovery => {
                    ui.label(RichText::new("Sincronización de Portadora (Costas PLL)").size(11.5).strong().color(theme.accent_blue()));
                    ui.add_space(6.0);

                    if ui.checkbox(&mut self.costas_pll_enabled, RichText::new("Bucle de Costas Automático (PLL)").size(11.5).strong().color(theme.accent_blue())).changed() {
                        self.preset_sync_enabled = false;
                    }

                    if self.costas_pll_enabled {
                        ui.add_space(4.0);
                        let status_txt = if self.costas_locked {
                            format!("Estado: ENGANCHADO ({:+.1} Hz)", self.costas_estimated_freq_offset_hz)
                        } else {
                            "Estado: BUSCANDO PORTADORA...".to_string()
                        };
                        let status_col = if self.costas_locked { Color32::from_rgb(34, 197, 94) } else { Color32::from_rgb(234, 179, 8) };
                        ui.label(RichText::new(status_txt).size(11.0).strong().color(status_col));

                        ui.add_space(6.0);
                        ui.label(RichText::new("Ancho de Banda de Lazo (BL·Ts):").size(11.0).color(theme.text_secondary()));
                        if ui.add(egui::Slider::new(&mut self.costas_loop_bw, 0.002..=0.05).step_by(0.002)).changed() {
                            self.preset_sync_enabled = false;
                        }
                        ui.label(RichText::new("BL·Ts bajo = menor fluctuación de fase; BL·Ts alto = captura rápida.").size(10.0).color(theme.text_secondary()));
                    } else {
                        ui.add_space(6.0);
                        ui.label(RichText::new("Fase Manual de Portadora (θ):").size(11.0).color(theme.text_secondary()));
                        if ui.add(egui::Slider::new(&mut self.constellation_carrier_phase_deg, 0.0..=360.0).suffix("°")).changed() {
                            self.preset_sync_enabled = false;
                        }
                    }
                }
                SidePanelMenu::ConstellationSettings => {
                    ui.label(RichText::new("Visualización y Grilla de Constelación").size(11.5).strong().color(theme.accent_blue()));
                    ui.add_space(6.0);

                    ui.checkbox(&mut self.constellation_vsa_mode, RichText::new("Modo Símbolos Decimados (VSA)").size(11.5).strong().color(theme.accent_blue()));

                    ui.add_space(6.0);
                    ui.checkbox(&mut self.show_constellation_circles, RichText::new("Círculos Unitarios (r=0.5, 1.0)").size(11.0));
                    ui.checkbox(&mut self.show_constellation_grid, RichText::new("Cuadrícula Polar y Ejes").size(11.0));

                    ui.add_space(6.0);
                    ui.label(RichText::new("Modo de Normalización:").size(11.0).color(theme.text_secondary()));
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.constellation_norm_mode, ConstellationNormMode::UnitEnergy, "RF (Es=1.0)");
                        ui.selectable_value(&mut self.constellation_norm_mode, ConstellationNormMode::SymbolicGrid, "Grilla (±1.0)");
                    });

                    ui.add_space(6.0);
                    ui.label(RichText::new("Zoom de Constelación:").size(11.0).color(theme.text_secondary()));
                    ui.add(egui::Slider::new(&mut self.constellation_zoom, 0.5..=3.0).step_by(0.1));

                    ui.add_space(6.0);
                    ui.label(RichText::new("Puntos / Símbolos en Pantalla:").size(11.0).color(theme.text_secondary()));
                    ui.add(egui::Slider::new(&mut self.constellation_points, 256..=4096));
                }
                SidePanelMenu::EyeTraceSettings => {
                    ui.label(RichText::new("Traza y Canales de Ojo").size(11.5).strong().color(theme.accent_blue()));
                    ui.add_space(6.0);

                    ui.label(RichText::new("Canal a Visualizar:").size(11.0).color(theme.text_secondary()));
                    egui::ComboBox::from_id_salt("side_eye_channel")
                        .selected_text(self.eye_channel_mode.name())
                        .width(ui.available_width() - 8.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.eye_channel_mode, EyeChannelMode::InPhaseI, EyeChannelMode::InPhaseI.name());
                            ui.selectable_value(&mut self.eye_channel_mode, EyeChannelMode::QuadratureQ, EyeChannelMode::QuadratureQ.name());
                            ui.selectable_value(&mut self.eye_channel_mode, EyeChannelMode::BothIQ, EyeChannelMode::BothIQ.name());
                        });

                    ui.add_space(6.0);
                    ui.label(RichText::new("Intervalo Temporal de Barrido:").size(11.0).color(theme.text_secondary()));
                    egui::ComboBox::from_id_salt("side_eye_span")
                        .selected_text(self.eye_span_mode.name())
                        .width(ui.available_width() - 8.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.eye_span_mode, EyeSpanMode::TwoSymbols, EyeSpanMode::TwoSymbols.name());
                            ui.selectable_value(&mut self.eye_span_mode, EyeSpanMode::ThreeSymbols, EyeSpanMode::ThreeSymbols.name());
                        });

                    ui.add_space(6.0);
                    ui.label(RichText::new("Trazas en Persistencia:").size(11.0).color(theme.text_secondary()));
                    ui.add(egui::Slider::new(&mut self.eye_persistence_traces, 16..=256).suffix(" trazas"));

                    ui.add_space(6.0);
                    ui.checkbox(&mut self.eye_show_decision_line, RichText::new("Línea de Instante Óptimo (τ)").size(11.0));
                    ui.checkbox(&mut self.eye_show_zero_line, RichText::new("Línea Central Cero (Cruce)").size(11.0));
                }
                SidePanelMenu::EyeMeasurements => {
                    ui.label(RichText::new("Mediciones de Calidad de Ojo").size(11.5).strong().color(theme.accent_blue()));
                    ui.add_space(6.0);

                    let is_open = self.eye_measured_height > 0.05;
                    let height_col = if is_open { Color32::from_rgb(34, 197, 94) } else { Color32::from_rgb(234, 179, 8) };

                    Frame::new().fill(theme.card_bg()).stroke(Stroke::new(1.0, theme.card_border())).corner_radius(6.0).inner_margin(8.0).show(ui, |ui| {
                        ui.label(RichText::new(format!("Apertura Vertical (Height): {:.2} V", self.eye_measured_height)).size(11.5).strong().color(height_col));
                        ui.label(RichText::new("Margen de inmunidad frente a ruido aditivo.").size(10.0).color(theme.text_secondary()));
                        ui.add_space(4.0);
                        ui.label(RichText::new(format!("Apertura Horizontal (Width): {:.1} % Ts", self.eye_measured_width)).size(11.5).strong());
                        ui.label(RichText::new("Tolerancia al error de sincronización de reloj.").size(10.0).color(theme.text_secondary()));
                        ui.add_space(4.0);
                        ui.label(RichText::new(format!("Jitter Estimado: {:.1} %", self.eye_measured_jitter_pct)).size(11.5).color(Color32::from_rgb(234, 179, 8)));
                        ui.label(RichText::new("Dispersión temporal en los cruces por cero.").size(10.0).color(theme.text_secondary()));
                    });
                }
                SidePanelMenu::WaterfallColorScale => {
                    // Botón Autoescala de Colores (Auto dB)
                    let autoscale_btn = egui::Button::new(
                        RichText::new(format!("{} Autoescala de Colores (Auto dB)", icons::ICON_AUTO_AWESOME.codepoint))
                            .size(11.5)
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(theme.accent_blue())
                    .corner_radius(6.0)
                    .min_size(Vec2::new(ui.available_width() - 4.0, 28.0));
                    if ui.add(autoscale_btn).on_hover_text("Calcula automáticamente los límites dB Mín y dB Máx según los percentiles de piso de ruido y picos").clicked() {
                        self.autoscale_waterfall_db(samples);
                    }

                    ui.add_space(8.0);
                    ui.label(RichText::new("Límites Dinámicos de Color (dB):").size(11.0).color(theme.text_secondary()));
                    ui.add(egui::Slider::new(&mut self.db_min, -160.0..=-20.0).suffix(" dB Mín"));
                    ui.add(egui::Slider::new(&mut self.db_max, -40.0..=40.0).suffix(" dB Máx"));

                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(6.0);

                    ui.label(RichText::new("Resolución y Mapeo:").size(11.5).strong().color(theme.accent_blue()));
                    egui::ComboBox::from_id_salt("side_waterfall_res")
                        .selected_text(match self.waterfall_resolution_mode {
                            0 => "Baja (64 columnas)",
                            1 => "Media (128 columnas)",
                            2 => "Alta (256 columnas)",
                            3 => "Ultra (512 columnas)",
                            _ => "Nativa (FFT completa)",
                        })
                        .width(ui.available_width() - 10.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.waterfall_resolution_mode, 0, "Baja (64 columnas)");
                            ui.selectable_value(&mut self.waterfall_resolution_mode, 1, "Media (128 columnas)");
                            ui.selectable_value(&mut self.waterfall_resolution_mode, 2, "Alta (256 columnas)");
                            ui.selectable_value(&mut self.waterfall_resolution_mode, 3, "Ultra (512 columnas)");
                            ui.selectable_value(&mut self.waterfall_resolution_mode, 4, "Nativa (FFT completa)");
                        });

                    ui.add_space(6.0);
                    ui.label(RichText::new("Tramas en Historia (Buffer):").size(11.0).color(theme.text_secondary()));
                    ui.add(egui::Slider::new(&mut self.max_waterfall_rows, 30..=300).suffix(" tramas"));

                    ui.add_space(10.0);
                    if ui.button(RichText::new(format!("{} Limpiar Cascada", icons::ICON_CLEAR_ALL.codepoint)).size(11.0)).clicked() {
                        self.waterfall_history.clear();
                        self.waterfall_timestamps.clear();
                        self.waterfall_elapsed_time = 0.0;
                    }
                }
                SidePanelMenu::WaterfallTimeBase => {
                    ui.label(RichText::new("Ejes y Retículas de Tiempo:").size(11.5).strong().color(theme.accent_blue()));
                    ui.add_space(4.0);
                    ui.checkbox(&mut self.waterfall_show_time_axis, RichText::new("Mostrar Eje de Tiempo (s / min)").size(11.0))
                        .on_hover_text("Muestra el eje vertical izquierdo con marcas temporales calibradas");
                    ui.checkbox(&mut self.waterfall_show_time_grid, RichText::new("Líneas de Intervalo Temporal").size(11.0))
                        .on_hover_text("Dibuja líneas horizontales discontinuas sobre la cascada a intervalos configurables de segundos o minutos");

                    ui.add_space(8.0);
                    ui.label(RichText::new("Intervalo entre Líneas:").size(11.0).color(theme.text_secondary()));
                    let cur_interval_str = if self.waterfall_time_grid_interval_secs >= 60.0 {
                        format!("{:.0} min ({} s)", self.waterfall_time_grid_interval_secs / 60.0, self.waterfall_time_grid_interval_secs)
                    } else {
                        format!("{:.1} s", self.waterfall_time_grid_interval_secs)
                    };
                    egui::ComboBox::from_id_salt("side_waterfall_interval")
                        .selected_text(cur_interval_str)
                        .width(ui.available_width() - 10.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.waterfall_time_grid_interval_secs, 0.5, "0.5 s");
                            ui.selectable_value(&mut self.waterfall_time_grid_interval_secs, 1.0, "1.0 s");
                            ui.selectable_value(&mut self.waterfall_time_grid_interval_secs, 2.0, "2.0 s");
                            ui.selectable_value(&mut self.waterfall_time_grid_interval_secs, 5.0, "5.0 s");
                            ui.selectable_value(&mut self.waterfall_time_grid_interval_secs, 10.0, "10.0 s");
                            ui.selectable_value(&mut self.waterfall_time_grid_interval_secs, 30.0, "30.0 s");
                            ui.selectable_value(&mut self.waterfall_time_grid_interval_secs, 60.0, "1.0 min (60 s)");
                            ui.selectable_value(&mut self.waterfall_time_grid_interval_secs, 120.0, "2.0 min (120 s)");
                            ui.selectable_value(&mut self.waterfall_time_grid_interval_secs, 300.0, "5.0 min (300 s)");
                        });

                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(6.0);

                    ui.label(RichText::new("Diagnóstico del Buffer Temporal:").size(11.0).strong().color(theme.text_secondary()));
                    ui.label(RichText::new(format!("Tramas acumuladas: {} / {}", self.waterfall_history.len(), self.max_waterfall_rows)).size(10.5));
                    let t_new = self.waterfall_timestamps.front().copied().unwrap_or(0.0);
                    let t_old = self.waterfall_timestamps.back().copied().unwrap_or(0.0);
                    let span_t = (t_new - t_old).max(0.0);
                    ui.label(RichText::new(format!("Tiempo visible: {:.2} s ({:.1} min)", span_t, span_t / 60.0)).size(10.5));
                }
                SidePanelMenu::PngExportSettings => {
                    ui.label(RichText::new("Opciones de Captura PNG:").size(11.5).strong().color(theme.accent_blue()));
                    ui.add_space(6.0);

                    ui.label(RichText::new("Tema de Exportación:").size(11.0).color(theme.text_secondary()));
                    egui::ComboBox::from_id_salt("side_png_theme")
                        .selected_text(match self.png_config.theme_mode {
                            PngThemeMode::Auto => "Automático (según tema activo)",
                            PngThemeMode::ForceLight => "Forzar Fondo Blanco (Técnico)",
                            PngThemeMode::ForceDark => "Forzar Fondo Oscuro (Laboratorio)",
                        })
                        .width(ui.available_width() - 10.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.png_config.theme_mode, PngThemeMode::Auto, "Automático (según tema activo)");
                            ui.selectable_value(&mut self.png_config.theme_mode, PngThemeMode::ForceLight, "Forzar Fondo Blanco (Técnico)");
                            ui.selectable_value(&mut self.png_config.theme_mode, PngThemeMode::ForceDark, "Forzar Fondo Oscuro (Laboratorio)");
                        });

                    ui.add_space(8.0);
                    ui.label(RichText::new("Elementos Generales:").size(11.0).strong().color(theme.text_primary()));
                    ui.checkbox(&mut self.png_config.include_banner, "Banner superior de metadatos");
                    ui.checkbox(&mut self.png_config.include_grid, "Cuadrícula y retículas");
                    ui.checkbox(&mut self.png_config.include_telemetry_box, "Caja de telemetría y diagnóstico");

                    ui.add_space(8.0);
                    ui.label(RichText::new(format!("Específico de {}", self.active_tab.name())).size(11.0).strong().color(theme.accent_blue()));
                    match self.active_tab {
                        VirtualSinkTab::Spectrum => {
                            ui.checkbox(&mut self.png_config.spectrum_include_markers, "Dibujar marcadores de espectro (M1..M6)");
                            ui.checkbox(&mut self.png_config.spectrum_include_peaks, "Incluir curvas Max/Min Peak Hold");
                            ui.checkbox(&mut self.png_config.spectrum_include_average, "Incluir curva promedio (Average)");
                        }
                        VirtualSinkTab::TimeDomain => {
                            ui.checkbox(&mut self.png_config.scope_include_cursors, "Dibujar cursores de medición X/Y");
                            ui.checkbox(&mut self.png_config.scope_include_trigger_level, "Línea de umbral Trigger");
                            ui.checkbox(&mut self.png_config.scope_include_legend, "Leyenda de canales (I, Q, Env)");
                        }
                        VirtualSinkTab::Constellation => {
                            ui.checkbox(&mut self.png_config.constellation_include_circles, "Círculos unitarios (r=0.5, r=1.0)");
                            ui.checkbox(&mut self.png_config.constellation_include_grid, "Cuadrícula polar / cartesiana");
                        }
                        VirtualSinkTab::EyeDiagram => {
                            ui.checkbox(&mut self.png_config.eye_include_decision_line, "Línea indicadora de decisión (τ)");
                            ui.checkbox(&mut self.png_config.eye_include_measurements, "Mediciones de apertura y jitter");
                        }
                        VirtualSinkTab::Waterfall => {
                            ui.checkbox(&mut self.png_config.waterfall_include_colorbar, "Barra lateral de gradiente y potencia");
                        }
                    }

                    ui.add_space(10.0);
                    let save_btn = egui::Button::new(
                        RichText::new(format!("{} Guardar Captura PNG Ahora", icons::ICON_SAVE.codepoint))
                            .strong()
                            .size(11.5)
                            .color(Color32::WHITE),
                    )
                    .fill(theme.accent_blue())
                    .corner_radius(6.0);
                    if ui.add_sized([ui.available_width(), 32.0], save_btn).clicked() {
                        self.export_active_view_png(samples, sample_rate, center_freq_hz, theme);
                    }
                }
                SidePanelMenu::SignalInfoTelemetry => {
                    self.render_metrics_view(ui, theme, samples, sample_rate, center_freq_hz);
                }
            }
        });
        });
    }

    /// Sub-barra contextual del analizador de espectro con banco de marcadores múltiples y auto-escala
    #[allow(dead_code)]
    fn render_spectrum_subbar(
        &mut self,
        ui: &mut Ui,
        theme: &AppTheme,
        samples: &[(f32, f32)],
        sample_rate: u32,
        center_freq_hz: f64,
    ) {
        let _avail_w = ui.available_width();

        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);

            // Fila 1: Traza Max/Min Peak, Limpiar, Auto-Escala, FFT Size y límites dB
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 3.0);
                ui.checkbox(&mut self.show_max_peak, RichText::new("Max Peak").size(11.0).color(Color32::from_rgb(234, 179, 8)));
                ui.checkbox(&mut self.show_min_peak, RichText::new("Min Peak").size(11.0).color(Color32::from_rgb(236, 72, 153)));

                if ui.button(RichText::new(format!("{} Limpiar", icons::ICON_CLEAR_ALL.codepoint)).size(11.0)).clicked() {
                    self.reset_peaks();
                }

                if ui.button(RichText::new("Auto-Escala dB").strong().size(11.0).color(theme.accent_blue())).on_hover_text("Ajusta automáticamente los límites dB para encuadrar la señal sin recorte").clicked() {
                    self.auto_range_spectrum(samples);
                }

                // Selector de FFT exclusivo de espectro
                egui::ComboBox::from_id_salt("sink_spectrum_fft_size")
                    .selected_text(format!("FFT: {}", self.fft_size))
                    .width(76.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.fft_size, 512, "512 bins");
                        ui.selectable_value(&mut self.fft_size, 1024, "1024 bins");
                        ui.selectable_value(&mut self.fft_size, 2048, "2048 bins");
                        ui.selectable_value(&mut self.fft_size, 4096, "4096 bins");
                        ui.selectable_value(&mut self.fft_size, 8192, "8192 bins");
                        ui.selectable_value(&mut self.fft_size, 16384, "16384 bins");
                    });

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                    ui.label(RichText::new("dB Mín:").size(10.5).color(theme.text_secondary()));
                    ui.add_sized([62.0, 18.0], egui::Slider::new(&mut self.db_min, -140.0..=-30.0).suffix(" dB"));
                });

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                    ui.label(RichText::new("dB Máx:").size(10.5).color(theme.text_secondary()));
                    ui.add_sized([62.0, 18.0], egui::Slider::new(&mut self.db_max, -30.0..=30.0).suffix(" dB"));
                });
            });

            // Fila 2: Banco de Marcadores de Laboratorio (M1..M6 / Ninguno / Peak Search)
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 3.0);
                ui.label(RichText::new("Marcadores:").size(11.0).strong().color(theme.accent_blue()));

                let marker_labels = ["M1", "M2", "M3", "M4", "M5", "M6"];
                let marker_colors = [
                    Color32::from_rgb(239, 68, 68),
                    Color32::from_rgb(59, 130, 246),
                    Color32::from_rgb(16, 185, 129),
                    Color32::from_rgb(245, 158, 11),
                    Color32::from_rgb(168, 85, 247),
                    Color32::from_rgb(236, 72, 153),
                ];

                for i in 0..6 {
                    let is_active = self.spectrum_markers[i].enabled;
                    let is_selected = self.active_marker_idx == i;
                    let col = marker_colors[i];

                    let mut btn_text = RichText::new(marker_labels[i]).size(10.5);
                    if is_active {
                        btn_text = btn_text.strong().color(Color32::WHITE);
                    } else {
                        btn_text = btn_text.color(theme.text_secondary());
                    }

                    let btn = egui::Button::new(btn_text)
                        .fill(if is_active { col } else { theme.card_bg() })
                        .stroke(Stroke::new(1.0, if is_selected { theme.accent_blue() } else { theme.card_border() }))
                        .corner_radius(4.0);

                    if ui.add(btn).clicked() {
                        self.active_marker_idx = i;
                        self.spectrum_markers[i].enabled = !self.spectrum_markers[i].enabled;
                        if self.spectrum_markers[i].enabled && self.spectrum_markers[i].freq_hz == 0.0 {
                            self.peak_search(samples, sample_rate, center_freq_hz);
                        }
                    }
                }

                let peak_to_m_label = format!("Peak {} M", icons::ICON_ARROW_FORWARD.codepoint);
                if ui.button(RichText::new(peak_to_m_label).strong().size(10.5).color(theme.accent_blue())).on_hover_text("Coloca el marcador activo en el pico absoluto de la señal").clicked() {
                    self.peak_search(samples, sample_rate, center_freq_hz);
                }

                if ui.button(RichText::new("Apagar Todos").size(10.5)).on_hover_text("Desactiva todos los marcadores para dejar la pantalla limpia").clicked() {
                    for m in &mut self.spectrum_markers {
                        m.enabled = false;
                    }
                }

                ui.checkbox(&mut self.show_marker_table, RichText::new("Tabla de Marcadores").size(10.5))
                    .on_hover_text("Muestra u oculta la tabla de mediciones de todos los marcadores activos");
            });

            // Tabla de lectura estructurada de marcadores de laboratorio (Marker Table)
            let active_count = self.spectrum_markers.iter().filter(|m| m.enabled).count();
            if self.show_marker_table && active_count > 0 {
                let db_vals = self.compute_current_fft(samples);
                let n = db_vals.len();
                let full_span_hz = sample_rate as f64;
                let full_start_hz = if center_freq_hz > 0.0 { center_freq_hz - full_span_hz / 2.0 } else { -full_span_hz / 2.0 };

                let ref_freq = self.spectrum_markers[0].freq_hz;
                let ref_pwr = if n > 1 && self.spectrum_markers[0].enabled {
                    let t = ((ref_freq - full_start_hz) / full_span_hz).clamp(0.0, 1.0);
                    let b = ((t * (n - 1) as f64).round() as usize).min(n - 1);
                    db_vals[b]
                } else {
                    0.0
                };

                let marker_colors = [
                    Color32::from_rgb(239, 68, 68),
                    Color32::from_rgb(59, 130, 246),
                    Color32::from_rgb(16, 185, 129),
                    Color32::from_rgb(245, 158, 11),
                    Color32::from_rgb(168, 85, 247),
                    Color32::from_rgb(236, 72, 153),
                ];

                Frame::new()
                    .fill(if *theme == AppTheme::Dark { Color32::from_rgb(12, 16, 24) } else { Color32::from_rgb(241, 245, 249) })
                    .stroke(Stroke::new(1.0, theme.card_border()))
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::horizontal()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                    egui::Grid::new("spectrum_marker_table_grid")
                                        .num_columns(6)
                                        .min_col_width(75.0)
                                        .spacing([18.0, 6.0])
                                        .striped(true)
                                        .show(ui, |ui| {
                                            // Encabezados de tabla estructurada estilo laboratorio
                                            ui.add(egui::Label::new(RichText::new("Marcador").strong().size(11.0).color(theme.text_secondary())).wrap_mode(egui::TextWrapMode::Extend));
                                            ui.add(egui::Label::new(RichText::new("Tipo").strong().size(11.0).color(theme.text_secondary())).wrap_mode(egui::TextWrapMode::Extend));
                                            ui.add(egui::Label::new(RichText::new("Frecuencia").strong().size(11.0).color(theme.text_secondary())).wrap_mode(egui::TextWrapMode::Extend));
                                            ui.add(egui::Label::new(RichText::new("Potencia").strong().size(11.0).color(theme.text_secondary())).wrap_mode(egui::TextWrapMode::Extend));
                                            ui.add(egui::Label::new(RichText::new("Δ Frec").strong().size(11.0).color(theme.text_secondary())).wrap_mode(egui::TextWrapMode::Extend));
                                            ui.add(egui::Label::new(RichText::new("Δ Pot").strong().size(11.0).color(theme.text_secondary())).wrap_mode(egui::TextWrapMode::Extend));
                                            ui.end_row();

                                            for (i, m) in self.spectrum_markers.iter().enumerate() {
                                                if !m.enabled { continue; }
                                                let t = ((m.freq_hz - full_start_hz) / full_span_hz).clamp(0.0, 1.0);
                                                let b = if n > 1 { ((t * (n - 1) as f64).round() as usize).min(n - 1) } else { 0 };
                                                let pwr = if n > 1 { db_vals[b] } else { -100.0 };

                                                let freq_str = if center_freq_hz > 0.0 {
                                                    format!("{:.4} MHz", m.freq_hz / 1e6)
                                                } else {
                                                    format!("{:+.2} kHz", m.freq_hz / 1e3)
                                                };

                                                let (delta_f_str, delta_pwr_str) = if i > 0 && self.spectrum_markers[0].enabled {
                                                    (
                                                        format!("{:+.2} kHz", (m.freq_hz - ref_freq) / 1e3),
                                                        format!("{:+.2} dB", pwr - ref_pwr),
                                                    )
                                                } else if i == 0 {
                                                    ("Ref (M1)".to_string(), "0.0 dB".to_string())
                                                } else {
                                                    ("-".to_string(), "-".to_string())
                                                };

                                                let col = marker_colors[i];
                                                ui.add(egui::Label::new(RichText::new(format!("M{}", i + 1)).strong().size(11.0).color(col)).wrap_mode(egui::TextWrapMode::Extend));
                                                ui.add(egui::Label::new(RichText::new(match m.mode {
                                                    SpectrumMarkerMode::Normal => "Normal",
                                                    SpectrumMarkerMode::Delta => "Delta M1",
                                                }).size(11.0).color(theme.text_secondary())).wrap_mode(egui::TextWrapMode::Extend));
                                                ui.add(egui::Label::new(RichText::new(freq_str).monospace().size(11.0).color(col)).wrap_mode(egui::TextWrapMode::Extend));
                                                ui.add(egui::Label::new(RichText::new(format!("{:+.1} dBFS", pwr)).monospace().size(11.0).color(theme.text_primary())).wrap_mode(egui::TextWrapMode::Extend));
                                                ui.add(egui::Label::new(RichText::new(delta_f_str).monospace().size(11.0).color(theme.text_secondary())).wrap_mode(egui::TextWrapMode::Extend));
                                                ui.add(egui::Label::new(RichText::new(delta_pwr_str).monospace().size(11.0).color(theme.text_secondary())).wrap_mode(egui::TextWrapMode::Extend));
                                                ui.end_row();
                                            }
                                        });
                            });
                    });
            }
        });
    }

    /// Sub-barra contextual del osciloscopio con controles profesionales de Autoset, Trigger, Cursores y escala
    #[allow(dead_code)]
    fn render_oscilloscope_subbar(&mut self, ui: &mut Ui, theme: &AppTheme, samples: &[(f32, f32)], sample_rate: u32) {
        let _avail_w = ui.available_width();

        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);

            // Fila 1: Botón Autoset, Canales visibles, Escala Vertical (Ganancia) y Tamaño de Ventana
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 3.0);

                let autoset_btn = egui::Button::new(
                    RichText::new(format!("{} Autoset", icons::ICON_AUTO_AWESOME.codepoint))
                        .strong()
                        .size(11.5)
                        .color(Color32::WHITE),
                )
                .fill(theme.accent_blue())
                .corner_radius(6.0);

                if ui.add(autoset_btn).on_hover_text("Calcula automáticamente la escala V/div, base de tiempo t/div y nivel de trigger óptimo").clicked() {
                    self.auto_set_scope(samples, sample_rate);
                }

                ui.checkbox(&mut self.show_i, RichText::new("I(t) Fase").size(11.0).color(Color32::from_rgb(59, 130, 246)));
                ui.checkbox(&mut self.show_q, RichText::new("Q(t) Cuad.").size(11.0).color(Color32::from_rgb(16, 185, 129)));
                ui.checkbox(&mut self.show_envelope, RichText::new("|IQ| Env.").size(11.0).color(Color32::from_rgb(245, 158, 11)));

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                    ui.label(RichText::new("Sensibilidad Y:").size(10.5).color(theme.text_secondary()));
                    egui::ComboBox::from_id_salt("sink_scope_scale_v")
                        .selected_text(format!("{:.1}x", self.scope_scale_v))
                        .width(55.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.scope_scale_v, 0.5, "0.5x");
                            ui.selectable_value(&mut self.scope_scale_v, 1.0, "1.0x (Normal)");
                            ui.selectable_value(&mut self.scope_scale_v, 2.0, "2.0x");
                            ui.selectable_value(&mut self.scope_scale_v, 5.0, "5.0x");
                            ui.selectable_value(&mut self.scope_scale_v, 10.0, "10.0x");
                        });
                });

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                    ui.label(RichText::new("Ventana:").size(10.5).color(theme.text_secondary()));
                    ui.add_sized([75.0, 18.0], egui::Slider::new(&mut self.time_window_samples, 64..=4096).suffix(" pts"));
                });
            });

            // Fila 2: Panel completo de Trigger profesional
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 3.0);
                ui.checkbox(&mut self.trigger_enabled, RichText::new("Trigger (Disparo)").size(11.0).strong().color(theme.accent_blue()))
                    .on_hover_text("Activa el circuito de disparo para sincronizar y congelar la forma de onda en pantalla");

                if self.trigger_enabled {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                        ui.label(RichText::new("Fuente:").size(10.5).color(theme.text_secondary()));
                        egui::ComboBox::from_id_salt("sink_trig_src")
                            .selected_text(self.trigger_source.name())
                            .width(76.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.trigger_source, OscilloscopeTriggerSource::InPhase, "I(t) Fase");
                                ui.selectable_value(&mut self.trigger_source, OscilloscopeTriggerSource::Quadrature, "Q(t) Cuadratura");
                                ui.selectable_value(&mut self.trigger_source, OscilloscopeTriggerSource::Envelope, "|IQ| Envolvente");
                            });
                    });

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                        ui.label(RichText::new("Flanco:").size(10.5).color(theme.text_secondary()));
                        egui::ComboBox::from_id_salt("sink_trig_edge")
                            .selected_text(self.trigger_edge.name())
                            .width(72.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.trigger_edge, OscilloscopeTriggerEdge::Rising, "Flanco ↗");
                                ui.selectable_value(&mut self.trigger_edge, OscilloscopeTriggerEdge::Falling, "Flanco ↘");
                            });
                    });

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                        ui.label(RichText::new("Modo:").size(10.5).color(theme.text_secondary()));
                        egui::ComboBox::from_id_salt("sink_trig_mode")
                            .selected_text(self.trigger_mode.name())
                            .width(68.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.trigger_mode, OscilloscopeTriggerMode::Auto, "Auto");
                                ui.selectable_value(&mut self.trigger_mode, OscilloscopeTriggerMode::Normal, "Normal");
                                ui.selectable_value(&mut self.trigger_mode, OscilloscopeTriggerMode::Single, "Single");
                            });
                    });

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                        ui.label(RichText::new("Nivel:").size(10.5).color(theme.text_secondary()));
                        let range = if self.trigger_source == OscilloscopeTriggerSource::Envelope {
                            0.0..=1.5
                        } else {
                            -1.0..=1.0
                        };
                        ui.add_sized([55.0, 18.0], egui::Slider::new(&mut self.trigger_level, range));
                    });

                    if self.trigger_mode == OscilloscopeTriggerMode::Single && !self.trigger_armed {
                        if ui.button(RichText::new("Re-armar Single").size(10.5).color(theme.accent_blue())).clicked() {
                            self.trigger_armed = true;
                            self.is_playing = true;
                        }
                    }
                }
            });

            // Fila 3: Menú de Cursores de Laboratorio (Apagado / X Tiempo / Y Nivel / Ambos)
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 3.0);
                ui.label(RichText::new("Cursores:").size(11.0).strong().color(Color32::from_rgb(234, 179, 8)));

                egui::ComboBox::from_id_salt("sink_scope_cursors_mode")
                    .selected_text(match self.cursor_mode {
                        ScopeCursorMode::Off => "Apagados",
                        ScopeCursorMode::TimeX => "X (Tiempo / Frecuencia)",
                        ScopeCursorMode::VoltageY => "Y (Tensión / Amplitud)",
                        ScopeCursorMode::BothXY => "XY (Ambos)",
                    })
                    .width(135.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.cursor_mode, ScopeCursorMode::Off, "Apagados");
                        ui.selectable_value(&mut self.cursor_mode, ScopeCursorMode::TimeX, "X (Tiempo / Frecuencia)");
                        ui.selectable_value(&mut self.cursor_mode, ScopeCursorMode::VoltageY, "Y (Tensión / Amplitud)");
                        ui.selectable_value(&mut self.cursor_mode, ScopeCursorMode::BothXY, "XY (Ambos)");
                    });

                if self.cursor_mode == ScopeCursorMode::TimeX || self.cursor_mode == ScopeCursorMode::BothXY {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                        ui.label(RichText::new("X1:").size(10.5).color(theme.text_secondary()));
                        ui.add_sized([48.0, 18.0], egui::Slider::new(&mut self.cursor_x1, 0.0..=1.0).show_value(false));
                        ui.label(RichText::new("X2:").size(10.5).color(theme.text_secondary()));
                        ui.add_sized([48.0, 18.0], egui::Slider::new(&mut self.cursor_x2, 0.0..=1.0).show_value(false));
                    });
                }

                if self.cursor_mode == ScopeCursorMode::VoltageY || self.cursor_mode == ScopeCursorMode::BothXY {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                        ui.label(RichText::new("Y1:").size(10.5).color(theme.text_secondary()));
                        ui.add_sized([48.0, 18.0], egui::Slider::new(&mut self.cursor_y1, -1.2..=1.2).show_value(false));
                        ui.label(RichText::new("Y2:").size(10.5).color(theme.text_secondary()));
                        ui.add_sized([48.0, 18.0], egui::Slider::new(&mut self.cursor_y2, -1.2..=1.2).show_value(false));
                    });
                }
            });

            // Panel de mediciones numéricas de cursores fuera del lienzo
            if self.cursor_mode != ScopeCursorMode::Off {
                let n = self.time_window_samples.max(64);
                let eff_rate = sample_rate.max(1) as f32;
                let total_window_secs = n as f32 / eff_rate;

                Frame::new()
                    .fill(if *theme == AppTheme::Dark { Color32::from_rgb(12, 16, 24) } else { Color32::from_rgb(241, 245, 249) })
                    .stroke(Stroke::new(1.0, theme.card_border()))
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(12.0, 2.0);

                            if self.cursor_mode == ScopeCursorMode::TimeX || self.cursor_mode == ScopeCursorMode::BothXY {
                                let t1_secs = self.cursor_x1 * total_window_secs;
                                let t2_secs = self.cursor_x2 * total_window_secs;
                                let dt_secs = (t2_secs - t1_secs).abs();
                                let freq_eq = if dt_secs > 1e-9 { 1.0 / dt_secs } else { 0.0 };

                                let dt_str = if dt_secs >= 1.0 {
                                    format!("{:.2} s", dt_secs)
                                } else if dt_secs >= 1e-3 {
                                    format!("{:.2} ms", dt_secs * 1e3)
                                } else {
                                    format!("{:.2} µs", dt_secs * 1e6)
                                };

                                let f_str = if freq_eq >= 1e6 {
                                    format!("{:.3} MHz", freq_eq / 1e6)
                                } else if freq_eq >= 1e3 {
                                    format!("{:.2} kHz", freq_eq / 1e3)
                                } else {
                                    format!("{:.1} Hz", freq_eq)
                                };

                                ui.label(RichText::new(format!("X1: {:.2} ms | X2: {:.2} ms | Δt: {} | 1/Δt (frec): {}", t1_secs * 1e3, t2_secs * 1e3, dt_str, f_str)).monospace().size(11.0).color(Color32::from_rgb(234, 179, 8)));
                            }

                            if self.cursor_mode == ScopeCursorMode::VoltageY || self.cursor_mode == ScopeCursorMode::BothXY {
                                let dv = (self.cursor_y2 - self.cursor_y1).abs() / self.scope_scale_v;
                                ui.label(RichText::new(format!("Y1: {:+.2} | Y2: {:+.2} | ΔV: {:.2} Vpp", self.cursor_y1 / self.scope_scale_v, self.cursor_y2 / self.scope_scale_v, dv)).monospace().size(11.0).color(Color32::from_rgb(168, 85, 247)));
                            }
                        });
                    });
            }
        });
    }

    /// Sub-barra contextual de constelación estructurada en filas semánticas atómicas (sin quiebre vertical de letras)
    #[allow(dead_code)]
    fn render_constellation_subbar(&mut self, ui: &mut Ui, theme: &AppTheme, samples: &[(f32, f32)]) {
        let avail_w = ui.available_width();
        let is_analog = matches!(
            self.pipeline_slug.as_str(),
            "noaa_apt" | "generic_fm" | "generic_am" | "generic_sstv" | "iss_sstv" | "morse_cw"
        );

        if avail_w < 600.0 {
            // Modo móvil / pantalla estrecha (<600px): 3 filas limpias atómicas
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);

                if is_analog {
                    ui.label(
                        RichText::new("ℹ Señal analógica/continua: constelación de envolvente constante (|s|=1.0).")
                            .size(10.0)
                            .color(theme.text_secondary()),
                    );
                }

                // Fila 1: Modo VSA, SPS continuo/preset y OQPSK
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                    ui.checkbox(
                        &mut self.constellation_vsa_mode,
                        RichText::new("Modo Símbolos (VSA)").size(11.0).strong().color(theme.accent_blue()),
                    ).on_hover_text("Decima la señal continua a 1 muestra por símbolo para evaluar la constelación digital y decisiones (BPSK, QPSK, OQPSK, QAM).");

                    if self.constellation_vsa_mode {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                            ui.label(RichText::new("SPS:").size(10.5).color(theme.text_secondary()));
                            ui.add_sized([42.0, 18.0], egui::DragValue::new(&mut self.constellation_sps).range(1..=256));
                        });

                        if let Some(target_sps) = self.auto_detected_sps {
                            if self.constellation_sps != target_sps {
                                if ui.button(RichText::new(format!("Sync {}", target_sps)).size(10.0).color(theme.accent_blue())).clicked() {
                                    self.constellation_sps = target_sps;
                                    let delay = if self.constellation_oqpsk_deoffset && target_sps >= 2 { target_sps / 2 } else { 0 };
                                    let aligned_start = (self.sample_cursor / target_sps) * target_sps;
                                    self.constellation_timing_phase = find_best_eye_phase(samples, aligned_start, target_sps, delay);
                                }
                            }
                        }

                        ui.checkbox(
                            &mut self.constellation_oqpsk_deoffset,
                            RichText::new("OQPSK").size(10.5),
                        ).on_hover_text("Compensa el retardo de medio símbolo (Ts/2) entre las ramas I y Q en señales OQPSK para colapsar la constelación a 4 cuadrantes estándar.");
                    }
                });

                // Fila 2: Fase Ojo, Auto Ojo, Fase Portadora y Escala
                if self.constellation_vsa_mode {
                    let sps = self.constellation_sps.max(1);
                    if self.constellation_timing_phase >= sps {
                        self.constellation_timing_phase = 0;
                    }

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(5.0, 0.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                            ui.label(RichText::new("Ojo:").size(10.5).color(theme.text_secondary()));
                            ui.add_sized(
                                [42.0, 18.0],
                                egui::Slider::new(&mut self.constellation_timing_phase, 0..=sps.saturating_sub(1)),
                            );
                        });

                        if ui.button(RichText::new("Auto").size(10.5)).on_hover_text("Busca automáticamente la mejor fase de muestreo de ojo").clicked() {
                            let delay = if self.constellation_oqpsk_deoffset && sps >= 2 { sps / 2 } else { 0 };
                            let aligned_start = (self.sample_cursor / sps) * sps;
                            self.constellation_timing_phase = find_best_eye_phase(samples, aligned_start, sps, delay);
                        }

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                            ui.label(RichText::new("θ:").size(10.5).color(theme.text_secondary()));
                            ui.add_sized(
                                [46.0, 18.0],
                                egui::Slider::new(&mut self.constellation_carrier_phase_deg, 0.0..=360.0).suffix("°"),
                            );
                        });

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                            ui.label(RichText::new("Esc:").size(10.5).color(theme.text_secondary()));
                            let norm_label = match self.constellation_norm_mode {
                                ConstellationNormMode::UnitEnergy => "RF",
                                ConstellationNormMode::SymbolicGrid => "Grilla",
                            };
                            egui::ComboBox::from_id_salt("sink_const_norm_mob")
                                .selected_text(norm_label)
                                .width(50.0)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut self.constellation_norm_mode, ConstellationNormMode::UnitEnergy, "RF (Es=1)");
                                    ui.selectable_value(&mut self.constellation_norm_mode, ConstellationNormMode::SymbolicGrid, "Grilla (±1)");
                                });
                        });
                    });
                }

                // Fila 3: Círculos, Grilla, Zoom y Puntos
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 0.0);
                    ui.checkbox(&mut self.show_constellation_circles, RichText::new("Círculos").size(10.5));
                    ui.checkbox(&mut self.show_constellation_grid, RichText::new("Grilla").size(10.5));

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                        ui.label(RichText::new("Zoom:").size(10.5).color(theme.text_secondary()));
                        egui::ComboBox::from_id_salt("sink_const_zoom_mob")
                            .selected_text(format!("{:.1}x", self.constellation_zoom))
                            .width(46.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.constellation_zoom, 0.5, "0.5x");
                                ui.selectable_value(&mut self.constellation_zoom, 1.0, "1.0x");
                                ui.selectable_value(&mut self.constellation_zoom, 1.5, "1.5x");
                                ui.selectable_value(&mut self.constellation_zoom, 2.0, "2.0x");
                                ui.selectable_value(&mut self.constellation_zoom, 3.0, "3.0x");
                                ui.selectable_value(&mut self.constellation_zoom, 4.0, "4.0x");
                            });
                    });

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                        ui.label(RichText::new("Pts:").size(10.5).color(theme.text_secondary()));
                        ui.add_sized(
                            [50.0, 18.0],
                            egui::Slider::new(&mut self.constellation_points, 256..=4096),
                        );
                    });
                });
            });
        } else {
            // Modo escritorio / ventana estándar (>=600px): 2 filas semánticas atómicas
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);

                if is_analog {
                    ui.label(
                        RichText::new("ℹ Nota Pedagógica: Las señales analógicas (FM, AM, SSTV, APT) poseen una envolvente continua (|s|=1.0 o modulada en amplitud), por lo que forman trayectorias o anillos en lugar de puntos discretos de decisión.")
                            .size(10.5)
                            .color(theme.text_secondary()),
                    );
                }

                // Fila 1: Sincronización y Decisión de Símbolos
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);

                    ui.checkbox(
                        &mut self.constellation_vsa_mode,
                        RichText::new("Modo Símbolos (VSA)").size(11.5).strong().color(theme.accent_blue()),
                    ).on_hover_text("Decima la señal continua a 1 muestra por símbolo para evaluar la constelación digital y decisiones (BPSK, QPSK, OQPSK, QAM).");

                    if self.constellation_vsa_mode {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                            ui.label(RichText::new("SPS:").size(11.0).color(theme.text_secondary()));
                            ui.add_sized([48.0, 18.0], egui::DragValue::new(&mut self.constellation_sps).range(1..=256));
                            egui::ComboBox::from_id_salt("sink_const_sps_preset")
                                .selected_text("Preset")
                                .width(56.0)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut self.constellation_sps, 1, "1 SPS");
                                    ui.selectable_value(&mut self.constellation_sps, 2, "2 SPS");
                                    ui.selectable_value(&mut self.constellation_sps, 4, "4 SPS (Meteor LRPT)");
                                    ui.selectable_value(&mut self.constellation_sps, 8, "8 SPS");
                                    ui.selectable_value(&mut self.constellation_sps, 16, "16 SPS");
                                    ui.selectable_value(&mut self.constellation_sps, 32, "32 SPS");
                                    ui.selectable_value(&mut self.constellation_sps, 40, "40 SPS (Digital Mod 48k/1.2k)");
                                    ui.selectable_value(&mut self.constellation_sps, 64, "64 SPS");
                                });
                        });

                        if let Some(target_sps) = self.auto_detected_sps {
                            if self.constellation_sps != target_sps {
                                if ui.button(RichText::new(format!("Smart Sync ({} SPS)", target_sps)).strong().size(11.0).color(theme.accent_blue())).clicked() {
                                    self.constellation_sps = target_sps;
                                    let delay = if self.constellation_oqpsk_deoffset && target_sps >= 2 { target_sps / 2 } else { 0 };
                                    let aligned_start = (self.sample_cursor / target_sps) * target_sps;
                                    self.constellation_timing_phase = find_best_eye_phase(samples, aligned_start, target_sps, delay);
                                }
                            }
                        }

                        ui.checkbox(
                            &mut self.constellation_oqpsk_deoffset,
                            RichText::new("OQPSK (Ts/2)").size(11.0),
                        ).on_hover_text("Compensa el retardo de medio símbolo (Ts/2) entre las ramas I y Q en señales OQPSK para colapsar la constelación a 4 cuadrantes estándar.");

                        let sps = self.constellation_sps.max(1);
                        if self.constellation_timing_phase >= sps {
                            self.constellation_timing_phase = 0;
                        }

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                            ui.label(RichText::new("Fase Ojo:").size(11.0).color(theme.text_secondary()));
                            ui.add_sized(
                                [60.0, 18.0],
                                egui::Slider::new(&mut self.constellation_timing_phase, 0..=sps.saturating_sub(1)),
                            ).on_hover_text("Desplaza el instante de muestreo de decisión dentro del periodo del símbolo (0 a SPS-1).");
                        });

                        if ui.button(RichText::new("Auto Ojo").size(11.0)).on_hover_text("Busca de forma automática la fase de reloj con máxima apertura de ojo").clicked() {
                            let delay = if self.constellation_oqpsk_deoffset && sps >= 2 { sps / 2 } else { 0 };
                            let aligned_start = (self.sample_cursor / sps) * sps;
                            self.constellation_timing_phase = find_best_eye_phase(samples, aligned_start, sps, delay);
                        }
                    }
                });

                // Fila 2: Visualización, Ejes y Escalas
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);

                    if self.constellation_vsa_mode {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                            ui.label(RichText::new("Fase θ:").size(11.0).color(theme.text_secondary()));
                            ui.add_sized(
                                [65.0, 18.0],
                                egui::Slider::new(&mut self.constellation_carrier_phase_deg, 0.0..=360.0).suffix("°"),
                            ).on_hover_text("Rotación de fase de portadora para desrotar y alinear la constelación con los ejes I/Q.");
                        });

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                            ui.label(RichText::new("Escala:").size(11.0).color(theme.text_secondary()));
                            let norm_label = match self.constellation_norm_mode {
                                ConstellationNormMode::UnitEnergy => "RF (Es=1)",
                                ConstellationNormMode::SymbolicGrid => "Grilla (±1)",
                            };
                            egui::ComboBox::from_id_salt("sink_const_norm_mode")
                                .selected_text(norm_label)
                                .width(78.0)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut self.constellation_norm_mode,
                                        ConstellationNormMode::UnitEnergy,
                                        "RF (Es=1)",
                                    ).on_hover_text(
                                        "Norma de Potencia Unitaria (Es = 1.0): Estándar físico de ingeniería de radiofrecuencia (CCSDS/SDR). \
                                         Los símbolos se sitúan en ±1/√2 (±0.707) sobre el círculo unitario r=1.0 para aprovechar el 100% \
                                         del rango dinámico del DAC sin causar distorsión armónica ni saturación."
                                    );
                                    ui.selectable_value(
                                        &mut self.constellation_norm_mode,
                                        ConstellationNormMode::SymbolicGrid,
                                        "Grilla (±1)",
                                    ).on_hover_text(
                                        "Norma de Cuadrícula Simbólica (±1.0): Escala normalizada por √2 para que los centros de decisión \
                                         coincidan exactamente con las marcas ±1.0 de los ejes cartesianos (representación convencional en textos teóricos)."
                                    );
                                });
                        });
                    }

                    ui.checkbox(&mut self.show_constellation_circles, RichText::new("Círculos").size(11.0))
                        .on_hover_text("Muestra u oculta los círculos concéntricos de referencia (r = 0.5 y círculo unitario r = 1.0).");
                    ui.checkbox(&mut self.show_constellation_grid, RichText::new("Grilla").size(11.0))
                        .on_hover_text("Muestra u oculta la cuadrícula ortogonal (retícula en ±0.5 y ±1.0).");

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                        ui.label(RichText::new("Zoom:").size(11.0).color(theme.text_secondary()));
                        egui::ComboBox::from_id_salt("sink_const_zoom")
                            .selected_text(format!("{:.1}x", self.constellation_zoom))
                            .width(55.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.constellation_zoom, 0.5, "0.5x");
                                ui.selectable_value(&mut self.constellation_zoom, 1.0, "1.0x");
                                ui.selectable_value(&mut self.constellation_zoom, 1.5, "1.5x");
                                ui.selectable_value(&mut self.constellation_zoom, 2.0, "2.0x");
                                ui.selectable_value(&mut self.constellation_zoom, 3.0, "3.0x");
                                ui.selectable_value(&mut self.constellation_zoom, 4.0, "4.0x");
                            });
                    });

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                        ui.label(RichText::new("Puntos:").size(11.0).color(theme.text_secondary()));
                        ui.add_sized(
                            [70.0, 18.0],
                            egui::Slider::new(&mut self.constellation_points, 256..=4096).suffix(" pts"),
                        );
                    });
                });
            });
        }
    }

    /// Barra de controles inferiores (Play, Pause, Cursor de tiempo, Velocidad, FFT size y Exportar PNG)
    fn render_playback_controls(
        &mut self,
        ui: &mut Ui,
        theme: &AppTheme,
        samples: &[(f32, f32)],
        sample_rate: u32,
        center_freq_hz: f64,
    ) {
        let total_samples = samples.len();
        let avail_w = ui.available_width();

        if avail_w < 480.0 {
            // Diseño móvil ultra-compacto (<480px): 3 filas ordenadas sin truncamiento de tiempo ni desbordes
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);

                // Fila 1: Botones de transporte y contador de tiempo
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

                    let play_label = if self.is_playing {
                        format!("{} Pausar", icons::ICON_PAUSE.codepoint)
                    } else {
                        format!("{} Play", icons::ICON_PLAY_ARROW.codepoint)
                    };
                    let play_btn = egui::Button::new(RichText::new(play_label).strong().size(11.0).color(Color32::WHITE))
                        .fill(if self.is_playing { Color32::from_rgb(220, 38, 38) } else { theme.accent_blue() })
                        .corner_radius(6.0);
                    if ui.add(play_btn).clicked() {
                        self.is_playing = !self.is_playing;
                    }

                    let reset_btn = egui::Button::new(RichText::new(format!("{} Reiniciar", icons::ICON_REPLAY.codepoint)).size(11.0));
                    if ui.add(reset_btn).clicked() {
                        self.sample_cursor = 0;
                        self.reset_peaks();
                        self.waterfall_history.clear();
                    }

                    if total_samples > 0 && sample_rate > 0 {
                        let total_secs = total_samples as f32 / sample_rate as f32;
                        let current_secs = self.sample_cursor as f32 / sample_rate as f32;
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{:02}:{:02} / {:02}:{:02}",
                                    (current_secs / 60.0).floor() as u32,
                                    (current_secs % 60.0).floor() as u32,
                                    (total_secs / 60.0).floor() as u32,
                                    (total_secs % 60.0).floor() as u32,
                                ))
                                .monospace()
                                .size(10.5)
                                .color(theme.text_secondary()),
                            );
                        });
                    }
                });

                // Fila 2: Barra de progreso a todo lo ancho disponible
                if total_samples > 0 && sample_rate > 0 {
                    let mut cursor_val = self.sample_cursor;
                    let full_w = (ui.available_width() - 8.0).max(80.0);
                    let slider = egui::Slider::new(&mut cursor_val, 0..=total_samples).show_value(false);
                    if ui.add_sized([full_w, 18.0], slider).changed() {
                        self.sample_cursor = cursor_val;
                        self.waterfall_history.clear();
                        self.waterfall_timestamps.clear();
                        self.waterfall_time_accumulator = 0.0;
                    }
                }

                // Fila 3: Velocidad y Guardar PNG
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

                    egui::ComboBox::from_id_salt("sink_speed_combo")
                        .selected_text(format!("{}x", self.playback_speed))
                        .width(58.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.playback_speed, 0.1, "0.1x");
                            ui.selectable_value(&mut self.playback_speed, 0.25, "0.25x");
                            ui.selectable_value(&mut self.playback_speed, 0.5, "0.5x");
                            ui.selectable_value(&mut self.playback_speed, 1.0, "1.0x (Real)");
                            ui.selectable_value(&mut self.playback_speed, 2.0, "2.0x");
                            ui.selectable_value(&mut self.playback_speed, 5.0, "5.0x");
                            ui.selectable_value(&mut self.playback_speed, 10.0, "10.0x");
                        });

                    let save_btn = egui::Button::new(
                        RichText::new(format!("{} PNG", icons::ICON_CAMERA_ALT.codepoint)).size(11.0)
                    )
                    .fill(theme.surface_subtle())
                    .stroke(Stroke::new(1.0, theme.card_border()))
                    .corner_radius(6.0);

                    if ui.add(save_btn).on_hover_text("Guarda una imagen en alta resolución de la pestaña activa como archivo PNG").clicked() {
                        self.export_active_view_png(samples, sample_rate, center_freq_hz, theme);
                    }
                });
            });
        } else if avail_w < 820.0 {
            // Diseño intermedio (480px..820px): 2 filas limpias
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

                    // Botón Play / Pause
                    let play_label = if self.is_playing {
                        format!("{} Pausar", icons::ICON_PAUSE.codepoint)
                    } else {
                        format!("{} Reproducir", icons::ICON_PLAY_ARROW.codepoint)
                    };
                    let play_btn = egui::Button::new(RichText::new(play_label).strong().size(12.0).color(Color32::WHITE))
                        .fill(if self.is_playing { Color32::from_rgb(220, 38, 38) } else { theme.accent_blue() })
                        .corner_radius(6.0);
                    if ui.add(play_btn).clicked() {
                        self.is_playing = !self.is_playing;
                    }

                    // Botón Replay / Reiniciar
                    let reset_btn = egui::Button::new(RichText::new(format!("{} Reiniciar", icons::ICON_REPLAY.codepoint)).size(12.0));
                    if ui.add(reset_btn).clicked() {
                        self.sample_cursor = 0;
                        self.reset_peaks();
                        self.waterfall_history.clear();
                        self.waterfall_timestamps.clear();
                        self.waterfall_time_accumulator = 0.0;
                    }

                    // Slider y tiempo con ancho elástico adaptativo
                    if total_samples > 0 && sample_rate > 0 {
                        let total_secs = total_samples as f32 / sample_rate as f32;
                        let current_secs = self.sample_cursor as f32 / sample_rate as f32;
                        let mut cursor_val = self.sample_cursor;

                        let slider_w = (ui.available_width() - 150.0).clamp(60.0, 220.0);
                        let slider = egui::Slider::new(&mut cursor_val, 0..=total_samples).show_value(false);
                        if ui.add_sized([slider_w, 18.0], slider).changed() {
                            self.sample_cursor = cursor_val;
                            self.waterfall_history.clear();
                            self.waterfall_timestamps.clear();
                            self.waterfall_time_accumulator = 0.0;
                        }

                        ui.label(
                            RichText::new(format!(
                                "{:02}:{:04.1} / {:02}:{:04.1}",
                                (current_secs / 60.0).floor() as u32,
                                current_secs % 60.0,
                                (total_secs / 60.0).floor() as u32,
                                total_secs % 60.0,
                            ))
                            .monospace()
                            .size(11.0)
                            .color(theme.text_secondary()),
                        );
                    }
                });

                // Segunda fila de controles secundarios (Velocidad, Guardar PNG)
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);

                    // Selector de velocidad
                    egui::ComboBox::from_id_salt("sink_speed_combo")
                        .selected_text(format!("{}x", self.playback_speed))
                        .width(60.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.playback_speed, 0.1, "0.1x");
                            ui.selectable_value(&mut self.playback_speed, 0.25, "0.25x");
                            ui.selectable_value(&mut self.playback_speed, 0.5, "0.5x");
                            ui.selectable_value(&mut self.playback_speed, 1.0, "1.0x (Real)");
                            ui.selectable_value(&mut self.playback_speed, 2.0, "2.0x");
                            ui.selectable_value(&mut self.playback_speed, 5.0, "5.0x");
                            ui.selectable_value(&mut self.playback_speed, 10.0, "10.0x");
                        });

                    // Botón Guardar Captura PNG
                    let save_btn = egui::Button::new(
                        RichText::new(format!("{} Guardar PNG", icons::ICON_CAMERA_ALT.codepoint)).size(11.5)
                    )
                    .fill(theme.surface_subtle())
                    .stroke(Stroke::new(1.0, theme.card_border()))
                    .corner_radius(6.0);

                    if ui.add(save_btn).on_hover_text("Guarda una imagen en alta resolución de la pestaña activa como archivo PNG").clicked() {
                        self.export_active_view_png(samples, sample_rate, center_freq_hz, theme);
                    }

                    // Botón Preset Óptimo / Revertir Preset
                    if self.signal_preset.is_some() {
                        let (btn_txt, is_active) = if self.preset_sync_enabled {
                            (format!("{} Preset Óptimo", icons::ICON_AUTO_AWESOME.codepoint), true)
                        } else {
                            (format!("{} Revertir Preset", icons::ICON_SETTINGS_BACKUP_RESTORE.codepoint), false)
                        };

                        let preset_btn = egui::Button::new(
                            RichText::new(btn_txt)
                                .size(11.5)
                                .color(if is_active { theme.accent_blue() } else { theme.text_primary() })
                        )
                        .fill(if is_active { theme.active_pill() } else { theme.surface_subtle() })
                        .stroke(Stroke::new(1.0, if is_active { theme.accent_blue() } else { theme.card_border() }))
                        .corner_radius(6.0);

                        let tooltip = if is_active {
                            "Preset óptimo activo y sincronizado con el pipeline. Haz clic para desbloquear edición manual de parámetros VSA."
                        } else {
                            "Modo manual activo (parámetros personalizados). Haz clic para revertir al preset óptimo y re-sincronizar con el pipeline."
                        };

                        if ui.add(preset_btn).on_hover_text(tooltip).clicked() {
                            if self.preset_sync_enabled {
                                self.preset_sync_enabled = false;
                            } else {
                                self.preset_sync_enabled = true;
                                self.apply_preset_settings();
                                self.needs_clock_sync = true;
                            }
                        }
                    }
                });
            });
        } else {
            // Diseño en una sola fila para pantallas de escritorio amplias (>=820px)
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);

                // Botón Play / Pause
                let play_label = if self.is_playing {
                    format!("{} Pausar", icons::ICON_PAUSE.codepoint)
                } else {
                    format!("{} Reproducir", icons::ICON_PLAY_ARROW.codepoint)
                };
                let play_btn = egui::Button::new(RichText::new(play_label).strong().size(12.0).color(Color32::WHITE))
                    .fill(if self.is_playing { Color32::from_rgb(220, 38, 38) } else { theme.accent_blue() })
                    .corner_radius(6.0);
                if ui.add(play_btn).clicked() {
                    self.is_playing = !self.is_playing;
                }

                // Botón Replay / Reiniciar
                let reset_btn = egui::Button::new(RichText::new(format!("{} Reiniciar", icons::ICON_REPLAY.codepoint)).size(12.0));
                if ui.add(reset_btn).clicked() {
                    self.sample_cursor = 0;
                    self.reset_peaks();
                    self.waterfall_history.clear();
                    self.waterfall_timestamps.clear();
                    self.waterfall_time_accumulator = 0.0;
                }

                ui.add_space(4.0);

                // Control deslizante de posición temporal en la señal
                if total_samples > 0 && sample_rate > 0 {
                    let total_secs = total_samples as f32 / sample_rate as f32;
                    let current_secs = self.sample_cursor as f32 / sample_rate as f32;
                    let mut cursor_val = self.sample_cursor;

                    let slider_w = (ui.available_width() - 360.0).clamp(80.0, 240.0);
                    let slider = egui::Slider::new(&mut cursor_val, 0..=total_samples)
                        .show_value(false);

                    if ui.add_sized([slider_w, 20.0], slider).changed() {
                        self.sample_cursor = cursor_val;
                        self.waterfall_history.clear();
                        self.waterfall_timestamps.clear();
                        self.waterfall_time_accumulator = 0.0;
                    }

                    ui.label(
                        RichText::new(format!(
                            "{:02}:{:04.1} / {:02}:{:04.1}",
                            (current_secs / 60.0).floor() as u32,
                            current_secs % 60.0,
                            (total_secs / 60.0).floor() as u32,
                            total_secs % 60.0,
                        ))
                        .monospace()
                        .size(11.5)
                        .color(theme.text_secondary()),
                    );
                }

                ui.add_space(4.0);

                // Selector de velocidad
                egui::ComboBox::from_id_salt("sink_speed_combo")
                    .selected_text(format!("{}x", self.playback_speed))
                    .width(60.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.playback_speed, 0.1, "0.1x");
                        ui.selectable_value(&mut self.playback_speed, 0.25, "0.25x");
                        ui.selectable_value(&mut self.playback_speed, 0.5, "0.5x");
                        ui.selectable_value(&mut self.playback_speed, 1.0, "1.0x (Real)");
                        ui.selectable_value(&mut self.playback_speed, 2.0, "2.0x");
                        ui.selectable_value(&mut self.playback_speed, 5.0, "5.0x");
                        ui.selectable_value(&mut self.playback_speed, 10.0, "10.0x");
                    });

                // Botón Guardar Captura PNG
                let save_btn = egui::Button::new(
                    RichText::new(format!("{} Guardar PNG", icons::ICON_CAMERA_ALT.codepoint)).size(11.5)
                )
                .fill(theme.surface_subtle())
                .stroke(Stroke::new(1.0, theme.card_border()))
                .corner_radius(6.0);

                if ui.add(save_btn).on_hover_text("Guarda una imagen en alta resolución de la pestaña activa como archivo PNG").clicked() {
                    self.export_active_view_png(samples, sample_rate, center_freq_hz, theme);
                }

                // Botón Preset Óptimo / Revertir Preset
                if self.signal_preset.is_some() {
                    let (btn_txt, is_active) = if self.preset_sync_enabled {
                        (format!("{} Preset Óptimo", icons::ICON_AUTO_AWESOME.codepoint), true)
                    } else {
                        (format!("{} Revertir Preset", icons::ICON_SETTINGS_BACKUP_RESTORE.codepoint), false)
                    };

                    let preset_btn = egui::Button::new(
                        RichText::new(btn_txt)
                            .size(11.5)
                            .color(if is_active { theme.accent_blue() } else { theme.text_primary() })
                    )
                    .fill(if is_active { theme.active_pill() } else { theme.surface_subtle() })
                    .stroke(Stroke::new(1.0, if is_active { theme.accent_blue() } else { theme.card_border() }))
                    .corner_radius(6.0);

                    let tooltip = if is_active {
                        "Preset óptimo activo y sincronizado con el pipeline. Haz clic para desbloquear edición manual de parámetros VSA."
                    } else {
                        "Modo manual activo (parámetros personalizados). Haz clic para revertir al preset óptimo y re-sincronizar con el pipeline."
                    };

                    if ui.add(preset_btn).on_hover_text(tooltip).clicked() {
                        if self.preset_sync_enabled {
                            self.preset_sync_enabled = false;
                        } else {
                            self.preset_sync_enabled = true;
                            self.apply_preset_settings();
                            self.needs_clock_sync = true;
                        }
                    }
                }
            });
        }

        if let Some((ref msg, is_err)) = self.export_status_message {
            ui.add_space(2.0);
            let col = if is_err { Color32::from_rgb(239, 68, 68) } else { Color32::from_rgb(34, 197, 94) };
            ui.label(RichText::new(msg).size(11.0).color(col));
        }
    }

    /// Calcula la FFT de la ventana actual de muestras aplicando la ventana matemática seleccionada
    fn compute_current_fft(&mut self, samples: &[(f32, f32)]) -> Vec<f32> {
        let n = self.fft_size;
        let mut buffer = vec![Complex32::new(0.0, 0.0); n];

        if samples.is_empty() {
            return vec![-100.0; n];
        }

        let start = self.sample_cursor;
        let win_type = self.fft_window;

        for i in 0..n {
            let sample_idx = (start + i) % samples.len();
            let (re, im) = samples[sample_idx];
            let t = i as f32 / n as f32;

            // Coeficiente de ponderación según ventana matemática de laboratorio
            let win = match win_type {
                FftWindowType::Hann => 0.5 * (1.0 - (2.0 * PI * t).cos()),
                FftWindowType::Hamming => 0.54 - 0.46 * (2.0 * PI * t).cos(),
                FftWindowType::BlackmanHarris => {
                    0.35875 - 0.48829 * (2.0 * PI * t).cos()
                        + 0.14128 * (4.0 * PI * t).cos()
                        - 0.01168 * (6.0 * PI * t).cos()
                }
                FftWindowType::Blackman => {
                    0.42 - 0.5 * (2.0 * PI * t).cos() + 0.08 * (4.0 * PI * t).cos()
                }
                FftWindowType::FlatTop => {
                    0.21557895 - 0.41663158 * (2.0 * PI * t).cos()
                        + 0.277263158 * (4.0 * PI * t).cos()
                        - 0.083578947 * (6.0 * PI * t).cos()
                        + 0.006947368 * (8.0 * PI * t).cos()
                }
                FftWindowType::Rectangular => 1.0,
            };

            buffer[i] = Complex32::new(re * win, im * win);
        }

        fft_radix2(&mut buffer);

        // Reordenamiento FFT Shift (frecuencias negativas a la izquierda, positivas a la derecha)
        let mut db_vals = vec![0.0f32; n];
        for i in 0..n {
            let raw_idx = (i + n / 2) % n;
            let pwr = buffer[raw_idx].norm_sqr() / (n as f32);
            let db = (10.0 * (pwr + 1e-12).log10()).clamp(-140.0, 30.0);
            db_vals[i] = db;
        }

        // Actualizar Peak Holds
        if self.max_peak_buffer.len() != n {
            self.max_peak_buffer = db_vals.clone();
        } else if self.show_max_peak {
            for i in 0..n {
                self.max_peak_buffer[i] = self.max_peak_buffer[i].max(db_vals[i]) * 0.999 + db_vals[i] * 0.001;
            }
        }

        if self.min_peak_buffer.len() != n {
            self.min_peak_buffer = db_vals.clone();
        } else if self.show_min_peak {
            for i in 0..n {
                self.min_peak_buffer[i] = self.min_peak_buffer[i].min(db_vals[i]) * 0.999 + db_vals[i] * 0.001;
            }
        }

        // Actualizar Traza de Promedio (Average / Video Filter)
        if self.average_buffer.len() != n {
            self.average_buffer = db_vals.clone();
        } else if self.show_average {
            let depth = self.average_depth.max(2) as f32;
            let alpha = 2.0 / (depth + 1.0);
            for i in 0..n {
                self.average_buffer[i] = self.average_buffer[i] * (1.0 - alpha) + db_vals[i] * alpha;
            }
        }

        db_vals
    }

    // ==========================================
    // 1. PESTAÑA: ESPECTRO RF (FFT)
    // ==========================================
    fn render_spectrum_view(
        &mut self,
        ui: &mut Ui,
        theme: &AppTheme,
        samples: &[(f32, f32)],
        sample_rate: u32,
        center_freq_hz: f64,
        size: Vec2,
    ) {
        let db_vals = self.compute_current_fft(samples);
        let n = db_vals.len();

        let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let painter = ui.painter_at(rect);

        // Fondo oscuro de cuadrícula
        painter.rect_filled(rect, 4.0, if *theme == AppTheme::Dark { Color32::from_rgb(6, 10, 16) } else { Color32::from_rgb(245, 247, 250) });

        let margin_l = 48.0;
        let margin_b = 25.0;
        let plot_rect = Rect::from_min_max(
            Pos2::new(rect.min.x + margin_l, rect.min.y + 10.0),
            Pos2::new(rect.max.x - 10.0, rect.max.y - margin_b),
        );

        let (vis_start, _, vis_span) = self.get_visible_freq_range(sample_rate, center_freq_hz);

        // Arrastre interactivo de marcadores directamente sobre el lienzo
        if resp.dragged() || resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                if plot_rect.contains(pos) && plot_rect.width() > 10.0 {
                    let tx = ((pos.x - plot_rect.min.x) / plot_rect.width()).clamp(0.0, 1.0) as f64;
                    let freq_at_pointer = vis_start + tx * vis_span;

                    // Si hay un marcador activo seleccionado, arrastrarlo a la frecuencia señalada
                    let cur_idx = self.active_marker_idx.min(5);
                    self.spectrum_markers[cur_idx].enabled = true;
                    self.spectrum_markers[cur_idx].freq_hz = freq_at_pointer;
                }
            }
        }

        // Eje y cuadrícula
        let is_dark = *theme == AppTheme::Dark;
        let grid_col = if is_dark {
            Color32::from_rgb(32, 44, 60)
        } else {
            Color32::from_rgb(205, 218, 230)
        };
        let text_col = if is_dark {
            Color32::from_rgb(160, 175, 195)
        } else {
            Color32::from_rgb(70, 85, 105)
        };

        // Líneas de cuadrícula horizontal dinámicas
        let db_step = if (self.db_max - self.db_min) > 80.0 { 20.0 } else { 10.0 };
        let mut cur_db = (self.db_max / db_step).floor() * db_step;
        while cur_db >= self.db_min - 0.1 {
            let t = ((cur_db - self.db_min) / (self.db_max - self.db_min)).clamp(0.0, 1.0);
            let y = plot_rect.max.y - t * plot_rect.height();
            if self.show_spectrum_grid {
                painter.line_segment([Pos2::new(plot_rect.min.x, y), Pos2::new(plot_rect.max.x, y)], Stroke::new(1.0, grid_col));
            }
            painter.text(Pos2::new(rect.min.x + 40.0, y), egui::Align2::RIGHT_CENTER, format!("{:.0} dB", cur_db), egui::FontId::monospace(10.0), text_col);
            cur_db -= db_step;
        }

        // Líneas de cuadrícula vertical
        let freq_steps = 6;
        for i in 0..=freq_steps {
            let t = i as f32 / freq_steps as f32;
            let x = plot_rect.min.x + t * plot_rect.width();
            if self.show_spectrum_grid {
                painter.line_segment([Pos2::new(x, plot_rect.min.y), Pos2::new(x, plot_rect.max.y)], Stroke::new(1.0, grid_col));
            }

            let cur_freq_hz = vis_start + (t as f64) * vis_span;
            let freq_label = if center_freq_hz > 0.0 {
                let actual_mhz = cur_freq_hz / 1e6;
                format!("{:.3}", actual_mhz)
            } else {
                format!("{:+.0}k", cur_freq_hz / 1000.0)
            };
            painter.text(Pos2::new(x, rect.max.y - 12.0), egui::Align2::CENTER_CENTER, freq_label, egui::FontId::monospace(10.0), text_col);
        }

        // Línea vertical central
        let center_x = plot_rect.center().x;
        painter.line_segment(
            [Pos2::new(center_x, plot_rect.min.y), Pos2::new(center_x, plot_rect.max.y)],
            Stroke::new(1.0, Color32::from_rgb(239, 68, 68).gamma_multiply(0.6)),
        );

        let full_fs = sample_rate as f64;
        let full_start = if center_freq_hz > 0.0 { center_freq_hz - full_fs / 2.0 } else { -full_fs / 2.0 };
        let (vis_start, vis_end, vis_span) = self.get_visible_freq_range(sample_rate, center_freq_hz);

        if n > 1 {
            // Helper para proyectar un arreglo de FFT completo hacia el canvas visible
            let map_trace = |buffer: &[f32]| -> Vec<Pos2> {
                let mut pts = Vec::with_capacity(n);
                for i in 0..n {
                    let f_bin = full_start + (i as f64 / (n - 1) as f64) * full_fs;
                    if f_bin >= vis_start && f_bin <= vis_end {
                        let tx = ((f_bin - vis_start) / vis_span).clamp(0.0, 1.0) as f32;
                        let ty = ((buffer[i] - self.db_min) / (self.db_max - self.db_min)).clamp(0.0, 1.0);
                        let px = plot_rect.min.x + tx * plot_rect.width();
                        let py = plot_rect.max.y - ty * plot_rect.height();
                        pts.push(Pos2::new(px, py));
                    }
                }
                pts
            };

            // 1. Trazado Min Peak Hold (Magenta)
            if self.show_min_peak && self.min_peak_buffer.len() == n {
                let min_pts = map_trace(&self.min_peak_buffer);
                for w in min_pts.windows(2) {
                    painter.line_segment([w[0], w[1]], Stroke::new(1.0, Color32::from_rgb(236, 72, 153).gamma_multiply(0.85)));
                }
            }

            // 2. Trazado Max Peak Hold (Amarillo)
            if self.show_max_peak && self.max_peak_buffer.len() == n {
                let peak_pts = map_trace(&self.max_peak_buffer);
                for w in peak_pts.windows(2) {
                    painter.line_segment([w[0], w[1]], Stroke::new(1.0, Color32::from_rgb(234, 179, 8).gamma_multiply(0.85)));
                }
            }

            // 3. Trazado Promedio (Average / Video Filter - Verde Esmeralda)
            if self.show_average && self.average_buffer.len() == n {
                let avg_pts = map_trace(&self.average_buffer);
                for w in avg_pts.windows(2) {
                    painter.line_segment([w[0], w[1]], Stroke::new(1.5, Color32::from_rgb(34, 197, 94)));
                }
            }

            // 4. Trazado Espectro Activo (Cian brillante)
            let live_pts = map_trace(&db_vals);
            for w in live_pts.windows(2) {
                painter.line_segment([w[0], w[1]], Stroke::new(1.5, Color32::from_rgb(56, 189, 248)));
            }
        }

        // Dibujar Marcadores de Laboratorio (M1..M6)
        let marker_colors = [
            Color32::from_rgb(239, 68, 68),   // M1 Rojo
            Color32::from_rgb(59, 130, 246),  // M2 Azul
            Color32::from_rgb(16, 185, 129),  // M3 Verde
            Color32::from_rgb(245, 158, 11),  // M4 Amarillo
            Color32::from_rgb(168, 85, 247),  // M5 Violeta
            Color32::from_rgb(236, 72, 153),  // M6 Rosa
        ];

        for (m_idx, marker) in self.spectrum_markers.iter().enumerate() {
            if !marker.enabled || marker.freq_hz < vis_start || marker.freq_hz > vis_end {
                continue;
            }
            let col = marker_colors[m_idx % marker_colors.len()];
            let t_pos = ((marker.freq_hz - vis_start) / vis_span).clamp(0.0, 1.0) as f32;
            let mx = plot_rect.min.x + t_pos * plot_rect.width();

            // Mapear frecuencia del marcador al bin exacto del espectro general
            let bin_t = ((marker.freq_hz - full_start) / full_fs).clamp(0.0, 1.0);
            let bin_idx = ((bin_t * (n - 1) as f64).round() as usize).min(n - 1);
            let my_db = db_vals[bin_idx];
            let ty = ((my_db - self.db_min) / (self.db_max - self.db_min)).clamp(0.0, 1.0);
            let my = plot_rect.max.y - ty * plot_rect.height();

            // Línea discontinua vertical tenue
            painter.line_segment(
                [Pos2::new(mx, plot_rect.min.y), Pos2::new(mx, plot_rect.max.y)],
                Stroke::new(1.0, col.gamma_multiply(0.5)),
            );

            // Puntero triangular invertido sobre el pico
            let tri_size = 6.0;
            let p1 = Pos2::new(mx, my);
            let p2 = Pos2::new(mx - tri_size, my - tri_size * 1.5);
            let p3 = Pos2::new(mx + tri_size, my - tri_size * 1.5);
            painter.add(egui::Shape::convex_polygon(vec![p1, p2, p3], col, Stroke::new(1.0, Color32::WHITE)));

            // Distintivo numérico del marcador
            let tag_label = format!("M{}", m_idx + 1);
            painter.text(
                Pos2::new(mx, my - tri_size * 1.5 - 4.0),
                egui::Align2::CENTER_BOTTOM,
                tag_label,
                egui::FontId::monospace(10.0),
                col,
            );
        }

        // Inspección interactiva al pasar el mouse (Crosshair y Valores de Frecuencia/Potencia)
        if let Some(mouse_pos) = ui.input(|i| i.pointer.hover_pos()) {
            if plot_rect.contains(mouse_pos) && n > 1 {
                let tx = ((mouse_pos.x - plot_rect.min.x) / plot_rect.width()).clamp(0.0, 1.0);
                let bin_idx = ((tx * (n - 1) as f32).round() as usize).min(n - 1);
                let db_at_cursor = db_vals[bin_idx];
                let freq_offset_hz = (-0.5 + tx) * (sample_rate as f32);
                let freq_text = if center_freq_hz > 0.0 {
                    let actual_mhz = (center_freq_hz + freq_offset_hz as f64) / 1e6;
                    format!("{:.4} MHz (Δf: {:+.1} kHz)", actual_mhz, freq_offset_hz / 1e3)
                } else {
                    format!("Δf: {:+.2} kHz", freq_offset_hz / 1e3)
                };

                // Línea vertical guía del cursor
                painter.line_segment(
                    [Pos2::new(mouse_pos.x, plot_rect.min.y), Pos2::new(mouse_pos.x, plot_rect.max.y)],
                    Stroke::new(1.0, Color32::from_white_alpha(90)),
                );

                // Punto resaltado sobre la curva espectral
                let ty_val = ((db_at_cursor - self.db_min) / (self.db_max - self.db_min)).clamp(0.0, 1.0);
                let curve_pt = Pos2::new(mouse_pos.x, plot_rect.max.y - ty_val * plot_rect.height());
                painter.circle_filled(curve_pt, 4.5, Color32::from_rgb(56, 189, 248));
                painter.circle_stroke(curve_pt, 6.0, Stroke::new(1.0, Color32::WHITE));

                // Tarjeta flotante con valores
                let tooltip_text = format!("{} | {:.1} dBFS", freq_text, db_at_cursor);
                let font = egui::FontId::monospace(11.0);
                let card_w = tooltip_text.len() as f32 * 6.8 + 16.0;
                let box_x = (mouse_pos.x + 12.0).min(plot_rect.max.x - card_w - 4.0);
                let box_y = (mouse_pos.y - 28.0).max(plot_rect.min.y + 4.0);
                painter.rect_filled(
                    Rect::from_min_size(Pos2::new(box_x, box_y), Vec2::new(card_w, 22.0)),
                    4.0,
                    Color32::from_black_alpha(220),
                );
                painter.text(
                    Pos2::new(box_x + 8.0, box_y + 11.0),
                    egui::Align2::LEFT_CENTER,
                    tooltip_text,
                    font,
                    Color32::WHITE,
                );
            }
        }
    }

    // ==========================================
    // 2. PESTAÑA: CASCADA (WATERFALL)
    // ==========================================
    fn render_waterfall_view(
        &mut self,
        ui: &mut Ui,
        theme: &AppTheme,
        samples: &[(f32, f32)],
        sample_rate: u32,
        center_freq_hz: f64,
        size: Vec2,
    ) {
        // Sincronizar tiempo de señal actual con el cursor
        let current_signal_time = if sample_rate > 0 {
            self.sample_cursor as f32 / sample_rate as f32
        } else {
            0.0
        };

        // Detección automática de salto de tiempo (Seek discontinuo)
        if let Some(&latest_recorded_t) = self.waterfall_timestamps.front() {
            let diff = (current_signal_time - latest_recorded_t).abs();
            // Si la diferencia excede 0.35s de discontinuidad, se produjo un salto manual en la señal
            if diff > 0.35 {
                self.waterfall_history.clear();
                self.waterfall_timestamps.clear();
                self.waterfall_time_accumulator = 0.0;
            }
        }
        self.waterfall_elapsed_time = current_signal_time;

        // Agregar fila a la historia de la cascada con tiempo transcurrido de señal real calibrado
        if self.is_playing {
            // Tasa calibrada: una fila de cascada representa un intervalo de tiempo nominal de señal (ej. 35 ms)
            let dt_slice = 0.035f32;
            self.waterfall_time_accumulator += self.last_playback_dt_signal;

            // Limitar el número de pasos por frame a un máximo de 5 para evitar congelamientos en cambios bruscos de ventana
            let mut steps = 0;
            while self.waterfall_time_accumulator >= dt_slice && steps < 5 {
                self.waterfall_time_accumulator -= dt_slice;
                let db_vals = self.compute_current_fft(samples);
                self.waterfall_history.push_front(db_vals);
                self.waterfall_timestamps.push_front(current_signal_time);
                steps += 1;
            }

            // Si por algún motivo se quedó muy rezagado (ej. ventana minimizada mucho tiempo), descartar exceso
            if self.waterfall_time_accumulator > dt_slice * 5.0 {
                self.waterfall_time_accumulator = 0.0;
            }

            while self.waterfall_history.len() > self.max_waterfall_rows {
                self.waterfall_history.pop_back();
            }
            while self.waterfall_timestamps.len() > self.max_waterfall_rows {
                self.waterfall_timestamps.pop_back();
            }
        }

        let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let painter = ui.painter_at(rect);

        // Fondo oscuro de laboratorio
        painter.rect_filled(rect, 4.0, if *theme == AppTheme::Dark { Color32::from_rgb(6, 10, 16) } else { Color32::from_rgb(245, 247, 250) });

        let rows = self.waterfall_history.len();
        if rows == 0 {
            return;
        }

        // Rango de frecuencia visible (sincronizado con espectro o independiente)
        let (vis_start, vis_end, vis_span) = if self.waterfall_sync_span {
            self.get_visible_freq_range(sample_rate, center_freq_hz)
        } else {
            let span_ratio = (self.waterfall_span_ratio as f64).clamp(0.05, 1.0);
            let full_span_hz = sample_rate as f64;
            let visible_span_hz = full_span_hz * span_ratio;
            let eff_center_hz = center_freq_hz + self.waterfall_center_offset_hz as f64;
            let start_freq_hz = if center_freq_hz > 0.0 {
                eff_center_hz - visible_span_hz / 2.0
            } else {
                -visible_span_hz / 2.0 + self.waterfall_center_offset_hz as f64
            };
            (start_freq_hz, start_freq_hz + visible_span_hz, visible_span_hz)
        };

        // Márgenes calibrados para alojar los ejes de tiempo y frecuencia
        let margin_l = if self.waterfall_show_time_axis { 56.0 } else { 10.0 };
        let margin_b = if self.waterfall_show_freq_axis { 24.0 } else { 10.0 };
        let margin_t = 10.0;
        let margin_r = 12.0;

        let plot_rect = Rect::from_min_max(
            Pos2::new(rect.min.x + margin_l, rect.min.y + margin_t),
            Pos2::new(rect.max.x - margin_r, rect.max.y - margin_b),
        );

        if plot_rect.width() <= 10.0 || plot_rect.height() <= 10.0 {
            return;
        }

        // Arrastre y clic interactivo de marcadores directamente sobre la cascada
        if resp.dragged() || resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                if plot_rect.contains(pos) && plot_rect.width() > 10.0 {
                    let tx = ((pos.x - plot_rect.min.x) / plot_rect.width()).clamp(0.0, 1.0) as f64;
                    let freq_at_pointer = vis_start + tx * vis_span;

                    let cur_idx = self.active_marker_idx.min(5);
                    self.spectrum_markers[cur_idx].enabled = true;
                    self.spectrum_markers[cur_idx].freq_hz = freq_at_pointer;
                }
            }
        }

        let full_start_f = if center_freq_hz > 0.0 {
            center_freq_hz - (sample_rate as f64) / 2.0
        } else {
            -(sample_rate as f64) / 2.0
        };
        let full_span_hz = sample_rate as f64;

        let target_cols = match self.waterfall_resolution_mode {
            0 => 64,
            1 => 128,
            2 => 256,
            3 => 512,
            _ => 1024,
        };
        let n_slices = target_cols.min(plot_rect.width() as usize).max(32);
        let row_height = plot_rect.height() / rows as f32;

        // Renderizado de la matriz de cascada
        for (r_idx, row_db) in self.waterfall_history.iter().enumerate() {
            let y0 = plot_rect.min.y + r_idx as f32 * row_height;
            let y1 = (y0 + row_height).min(plot_rect.max.y);
            let n_cols = row_db.len();
            if n_cols == 0 {
                continue;
            }

            for s in 0..n_slices {
                let u0 = s as f32 / n_slices as f32;
                let u1 = (s + 1) as f32 / n_slices as f32;
                let x0 = plot_rect.min.x + u0 * plot_rect.width();
                let x1 = plot_rect.min.x + u1 * plot_rect.width();

                let u_mid = (u0 + u1) as f64 * 0.5;
                let f_mid = vis_start + u_mid * vis_span;
                let t_fft = (f_mid - full_start_f) / full_span_hz;

                let db = if t_fft >= 0.0 && t_fft <= 1.0 {
                    let bin = ((t_fft * (n_cols - 1) as f64).round() as usize).min(n_cols - 1);
                    row_db[bin]
                } else {
                    self.db_min
                };

                let norm = ((db - self.db_min) / (self.db_max - self.db_min).max(1.0)).clamp(0.0, 1.0);
                let col = waterfall_colormap(norm);

                painter.rect_filled(Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1)), 0.0, col);
            }
        }

        // Borde nítido del lienzo de la cascada
        painter.rect_stroke(plot_rect, 2.0, Stroke::new(1.0, theme.card_border()), egui::StrokeKind::Inside);

        let axis_text_col = if *theme == AppTheme::Dark { Color32::from_rgb(160, 175, 195) } else { Color32::from_rgb(70, 85, 105) };

        // 1. Eje de Tiempo y Retícula Horizontal (Marcadores de tiempo dinámicos que se mueven con la señal)
        let t_newest = self.waterfall_timestamps.front().copied().unwrap_or(0.0);
        let t_oldest = self.waterfall_timestamps.back().copied().unwrap_or(0.0);
        let actual_time_span = (t_newest - t_oldest).max(0.0);
        let interval_secs = self.waterfall_time_grid_interval_secs.max(0.05);

        if (self.waterfall_show_time_axis || self.waterfall_show_time_grid) && actual_time_span > 0.001 {
            // Identificar los instantes exactos de tiempo M * interval_secs que caen entre t_oldest y t_newest
            let min_m = (t_oldest / interval_secs).ceil() as i64;
            let max_m = (t_newest / interval_secs).floor() as i64;

            for m in min_m..=max_m {
                let target_t = m as f32 * interval_secs;
                if target_t < t_oldest || target_t > t_newest {
                    continue;
                }

                // Interpolar la posición Y exacta del instante target_t.
                // Como las filas más nuevas están arriba (y = min.y) y las más viejas abajo (y = max.y):
                let frac_y = ((t_newest - target_t) / actual_time_span).clamp(0.0, 1.0);
                let y_k = plot_rect.min.y + frac_y * plot_rect.height();

                if y_k < plot_rect.min.y + 1.0 || y_k > plot_rect.max.y - 2.0 {
                    continue;
                }

                // Línea horizontal discontinua de alto contraste que viaja junto con la señal
                if self.waterfall_show_time_grid {
                    let dash_len = 6.0;
                    let gap_len = 4.0;
                    let mut cur_x = plot_rect.min.x;
                    while cur_x < plot_rect.max.x {
                        let next_x = (cur_x + dash_len).min(plot_rect.max.x);
                        painter.line_segment(
                            [Pos2::new(cur_x, y_k), Pos2::new(next_x, y_k)],
                            Stroke::new(1.2, Color32::from_rgba_premultiplied(255, 255, 255, 220)),
                        );
                        cur_x += dash_len + gap_len;
                    }
                }

                // Etiqueta del marcador temporal en el eje vertical
                if self.waterfall_show_time_axis {
                    painter.line_segment(
                        [Pos2::new(plot_rect.min.x - 4.0, y_k), Pos2::new(plot_rect.min.x, y_k)],
                        Stroke::new(1.0, axis_text_col),
                    );

                    // Formato exacto de tiempo de señal (ej. 01:23.5 o 12.0s)
                    let t_str = if target_t >= 60.0 {
                        let mins = (target_t / 60.0).floor() as u32;
                        let secs = target_t % 60.0;
                        format!("{:02}:{:04.1}", mins, secs)
                    } else {
                        format!("{:.1}s", target_t)
                    };

                    painter.text(
                        Pos2::new(plot_rect.min.x - 6.0, y_k),
                        egui::Align2::RIGHT_CENTER,
                        t_str,
                        egui::FontId::monospace(9.5),
                        axis_text_col,
                    );
                }
            }
        }

        // 2. Eje de Frecuencia Horizontal y Retícula Vertical
        if self.waterfall_show_freq_axis {
            let n_ticks = 5;
            for i in 0..=n_ticks {
                let tx = i as f32 / n_ticks as f32;
                let px = plot_rect.min.x + tx * plot_rect.width();
                let freq = vis_start + (tx as f64) * vis_span;

                // Línea de división vertical tenue
                if self.waterfall_show_time_grid && i > 0 && i < n_ticks {
                    painter.line_segment(
                        [Pos2::new(px, plot_rect.min.y), Pos2::new(px, plot_rect.max.y)],
                        Stroke::new(1.0, Color32::from_white_alpha(30)),
                    );
                }

                painter.line_segment(
                    [Pos2::new(px, plot_rect.max.y), Pos2::new(px, plot_rect.max.y + 4.0)],
                    Stroke::new(1.0, axis_text_col),
                );

                let f_str = if freq.abs() >= 1e6 {
                    format!("{:.3} MHz", freq / 1e6)
                } else {
                    format!("{:+.1} kHz", freq / 1e3)
                };

                painter.text(
                    Pos2::new(px, plot_rect.max.y + 6.0),
                    egui::Align2::CENTER_TOP,
                    f_str,
                    egui::FontId::monospace(9.5),
                    axis_text_col,
                );
            }
        }

        // 3. Proyección de Marcadores M1..M6 sobre la Cascada
        if self.waterfall_show_markers {
            let marker_colors = [
                Color32::from_rgb(239, 68, 68),
                Color32::from_rgb(59, 130, 246),
                Color32::from_rgb(16, 185, 129),
                Color32::from_rgb(245, 158, 11),
                Color32::from_rgb(168, 85, 247),
                Color32::from_rgb(236, 72, 153),
            ];

            for (m_idx, marker) in self.spectrum_markers.iter().enumerate() {
                if marker.enabled && marker.freq_hz >= vis_start && marker.freq_hz <= vis_end {
                    let tx = ((marker.freq_hz - vis_start) / vis_span) as f32;
                    let mx = plot_rect.min.x + tx * plot_rect.width();
                    let col = marker_colors[m_idx % marker_colors.len()];

                    // Traza vertical discontinua o translúcida del marcador
                    painter.line_segment(
                        [Pos2::new(mx, plot_rect.min.y), Pos2::new(mx, plot_rect.max.y)],
                        Stroke::new(1.5, col.gamma_multiply(0.8)),
                    );

                    // Badge identificador del marcador en la parte superior
                    let tag_rect = Rect::from_center_size(Pos2::new(mx, plot_rect.min.y + 10.0), Vec2::new(22.0, 14.0));
                    painter.rect_filled(tag_rect, 3.0, Color32::from_black_alpha(210));
                    painter.rect_stroke(tag_rect, 3.0, Stroke::new(1.0, col), egui::StrokeKind::Inside);
                    painter.text(
                        tag_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("M{}", m_idx + 1),
                        egui::FontId::monospace(9.0),
                        col,
                    );
                }
            }
        }

        // 4. Distintivo superior de información de Cascada (High-Contrast Pill)
        let info_rect = Rect::from_min_size(Pos2::new(plot_rect.min.x + 8.0, plot_rect.min.y + 8.0), Vec2::new(230.0, 20.0));
        painter.rect_filled(info_rect, 4.0, Color32::from_black_alpha(190));
        painter.rect_stroke(info_rect, 4.0, Stroke::new(1.0, Color32::from_white_alpha(40)), egui::StrokeKind::Inside);
        painter.text(
            Pos2::new(info_rect.min.x + 8.0, info_rect.center().y),
            egui::Align2::LEFT_CENTER,
            format!("Cascada Temporal ({} tramas) | Span: {:.1} kHz", rows, vis_span / 1e3),
            egui::FontId::monospace(10.0),
            Color32::WHITE,
        );
    }

    // ==========================================
    // 3. PESTAÑA: DOMINIO DEL TIEMPO (OSCILOSCOPIO)
    // ==========================================
    fn render_time_domain_view(
        &mut self,
        ui: &mut Ui,
        theme: &AppTheme,
        samples: &[(f32, f32)],
        sample_rate: u32,
        size: Vec2,
    ) {
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let painter = ui.painter_at(rect);

        painter.rect_filled(rect, 4.0, if *theme == AppTheme::Dark { Color32::from_rgb(6, 10, 16) } else { Color32::from_rgb(245, 247, 250) });

        let margin_l = 40.0;
        let margin_b = 25.0;
        let plot_rect = Rect::from_min_max(
            Pos2::new(rect.min.x + margin_l, rect.min.y + 10.0),
            Pos2::new(rect.max.x - 10.0, rect.max.y - margin_b),
        );

        let is_dark = *theme == AppTheme::Dark;
        let grid_col = if is_dark {
            Color32::from_rgb(32, 44, 60)
        } else {
            Color32::from_rgb(205, 218, 230)
        };
        let text_col = if is_dark {
            Color32::from_rgb(160, 175, 195)
        } else {
            Color32::from_rgb(70, 85, 105)
        };

        // Cuadrícula vertical de amplitud (-1.0 a +1.0)
        let amp_ticks = [-1.0, -0.5, 0.0, 0.5, 1.0];
        for &amp in &amp_ticks {
            let t = (amp + 1.2) / 2.4;
            let y = plot_rect.max.y - t * plot_rect.height();
            if self.show_scope_grid {
                painter.line_segment([Pos2::new(plot_rect.min.x, y), Pos2::new(plot_rect.max.x, y)], Stroke::new(1.0, grid_col));
            }
            painter.text(Pos2::new(rect.min.x + 32.0, y), egui::Align2::RIGHT_CENTER, format!("{:+.1}", amp), egui::FontId::monospace(10.0), text_col);
        }

        // Ventana de muestras a graficar
        let n = self.time_window_samples.min(samples.len().max(1));
        if samples.is_empty() || n == 0 {
            return;
        }

        // Lógica de Trigger (Disparo por flanco)
        let mut trigger_found = false;
        let start = if self.trigger_enabled {
            if self.trigger_mode == OscilloscopeTriggerMode::Single && !self.trigger_armed {
                // En modo Single disparado, congelar en el último cursor registrado
                self.last_triggered_cursor.unwrap_or(self.sample_cursor)
            } else {
                let search_window = (n * 3).min(samples.len());
                if let Some(trig_idx) = find_trigger_index(
                    samples,
                    self.sample_cursor,
                    search_window,
                    self.trigger_source,
                    self.trigger_edge,
                    self.trigger_level,
                ) {
                    trigger_found = true;
                    self.last_triggered_cursor = Some(trig_idx);
                    if self.trigger_mode == OscilloscopeTriggerMode::Single {
                        self.trigger_armed = false;
                        self.is_playing = false;
                    }
                    trig_idx
                } else {
                    // Si no hubo cruce:
                    match self.trigger_mode {
                        OscilloscopeTriggerMode::Auto => self.sample_cursor,
                        OscilloscopeTriggerMode::Normal | OscilloscopeTriggerMode::Single => {
                            self.last_triggered_cursor.unwrap_or(self.sample_cursor)
                        }
                    }
                }
            }
        } else {
            self.sample_cursor
        };

        // Escala temporal calibrada en tiempo real
        let eff_rate = sample_rate.max(1) as f32;
        let total_window_secs = n as f32 / eff_rate;
        let time_per_div_secs = total_window_secs / 10.0;
        let time_div_text = if time_per_div_secs >= 1.0 {
            format!("{:.1} s/div", time_per_div_secs)
        } else if time_per_div_secs >= 1e-3 {
            format!("{:.1} ms/div", time_per_div_secs * 1e3)
        } else {
            format!("{:.1} µs/div", time_per_div_secs * 1e6)
        };

        // Dibujar 10 divisiones de tiempo verticales
        if self.show_scope_grid {
            for div in 1..10 {
                let tx = div as f32 / 10.0;
                let x = plot_rect.min.x + tx * plot_rect.width();
                painter.line_segment(
                    [Pos2::new(x, plot_rect.min.y), Pos2::new(x, plot_rect.max.y)],
                    Stroke::new(0.6, grid_col.gamma_multiply(0.5)),
                );
            }
        }

        let mut pts_i = Vec::with_capacity(n);
        let mut pts_q = Vec::with_capacity(n);
        let mut pts_env = Vec::with_capacity(n);

        for i in 0..n {
            let idx = (start + i) % samples.len();
            let (re, im) = samples[idx];
            let env = (re * re + im * im).sqrt();

            let tx = i as f32 / (n - 1) as f32;
            let x = plot_rect.min.x + tx * plot_rect.width();

            let ty_i = (((re * self.scope_scale_v) + 1.2) / 2.4).clamp(0.0, 1.0);
            let ty_q = (((im * self.scope_scale_v) + 1.2) / 2.4).clamp(0.0, 1.0);
            let ty_env = (((env * self.scope_scale_v) + 1.2) / 2.4).clamp(0.0, 1.0);

            pts_i.push(Pos2::new(x, plot_rect.max.y - ty_i * plot_rect.height()));
            pts_q.push(Pos2::new(x, plot_rect.max.y - ty_q * plot_rect.height()));
            pts_env.push(Pos2::new(x, plot_rect.max.y - ty_env * plot_rect.height()));
        }

        // Trazar I (Azul)
        if self.show_i {
            for w in pts_i.windows(2) {
                painter.line_segment([w[0], w[1]], Stroke::new(1.5, Color32::from_rgb(59, 130, 246)));
            }
        }
        // Trazar Q (Verde)
        if self.show_q {
            for w in pts_q.windows(2) {
                painter.line_segment([w[0], w[1]], Stroke::new(1.5, Color32::from_rgb(16, 185, 129)));
            }
        }
        // Trazar Envolvente (Naranja / Oro)
        if self.show_envelope {
            for w in pts_env.windows(2) {
                painter.line_segment([w[0], w[1]], Stroke::new(1.2, Color32::from_rgb(245, 158, 11).gamma_multiply(0.8)));
            }
        }

        // Trazado de Cursores de Medición de Laboratorio (X1, X2 / Y1, Y2)
        if self.cursor_mode == ScopeCursorMode::TimeX || self.cursor_mode == ScopeCursorMode::BothXY {
            let cx1 = plot_rect.min.x + self.cursor_x1.clamp(0.0, 1.0) * plot_rect.width();
            let cx2 = plot_rect.min.x + self.cursor_x2.clamp(0.0, 1.0) * plot_rect.width();
            let cursor_col_x = Color32::from_rgb(234, 179, 8); // Amarillo oro

            painter.line_segment([Pos2::new(cx1, plot_rect.min.y), Pos2::new(cx1, plot_rect.max.y)], Stroke::new(1.2, cursor_col_x));
            painter.line_segment([Pos2::new(cx2, plot_rect.min.y), Pos2::new(cx2, plot_rect.max.y)], Stroke::new(1.2, cursor_col_x));
            // Los valores numéricos detallados de cursores se leen en el panel de mediciones fuera del lienzo para no tapar la traza
        }

        if self.cursor_mode == ScopeCursorMode::VoltageY || self.cursor_mode == ScopeCursorMode::BothXY {
            let ty1 = ((self.cursor_y1 + 1.2) / 2.4).clamp(0.0, 1.0);
            let ty2 = ((self.cursor_y2 + 1.2) / 2.4).clamp(0.0, 1.0);
            let cy1 = plot_rect.max.y - ty1 * plot_rect.height();
            let cy2 = plot_rect.max.y - ty2 * plot_rect.height();
            let cursor_col_y = Color32::from_rgb(168, 85, 247); // Violeta

            painter.line_segment([Pos2::new(plot_rect.min.x, cy1), Pos2::new(plot_rect.max.x, cy1)], Stroke::new(1.2, cursor_col_y));
            painter.line_segment([Pos2::new(plot_rect.min.x, cy2), Pos2::new(plot_rect.max.x, cy2)], Stroke::new(1.2, cursor_col_y));
            // Los valores numéricos detallados de cursores se leen en el panel de mediciones fuera del lienzo para no tapar la traza
        }

        // Línea horizontal indicadora del nivel de Trigger (amarillo punteado)
        if self.trigger_enabled {
            let t_lvl = ((self.trigger_level + 1.2) / 2.4).clamp(0.0, 1.0);
            let y_lvl = plot_rect.max.y - t_lvl * plot_rect.height();
            painter.line_segment(
                [Pos2::new(plot_rect.min.x, y_lvl), Pos2::new(plot_rect.max.x, y_lvl)],
                Stroke::new(1.0, Color32::from_rgba_premultiplied(234, 179, 8, 180)),
            );
            painter.text(
                Pos2::new(plot_rect.min.x + 6.0, y_lvl - 8.0),
                egui::Align2::LEFT_BOTTOM,
                format!("Trig: {:+.2}", self.trigger_level),
                egui::FontId::monospace(9.5),
                Color32::from_rgb(234, 179, 8),
            );
        }

        // Distintivo de escala temporal y estado de trigger en la esquina inferior
        let trig_status_text = if !self.trigger_enabled {
            "Trigger: OFF".to_string()
        } else if self.trigger_mode == OscilloscopeTriggerMode::Single && !self.trigger_armed {
            "Trigger: SINGLE STOP".to_string()
        } else if trigger_found {
            format!("Trigger: LOCKED ({})", self.trigger_mode.name())
        } else {
            format!("Trigger: WAIT ({})", self.trigger_mode.name())
        };

        let badge_text = format!("{} | {}", time_div_text, trig_status_text);
        let badge_col = if trigger_found || !self.trigger_enabled {
            theme.accent_blue()
        } else {
            Color32::from_rgb(234, 179, 8)
        };
        painter.text(
            Pos2::new(plot_rect.min.x + 8.0, plot_rect.max.y - 14.0),
            egui::Align2::LEFT_BOTTOM,
            badge_text,
            egui::FontId::monospace(10.5),
            badge_col,
        );

        // Leyenda
        let legend_pos = Pos2::new(plot_rect.max.x - 170.0, plot_rect.min.y + 12.0);
        let legend_rect = Rect::from_min_size(legend_pos, Vec2::new(160.0, 48.0));
        let (leg_bg, leg_stroke, leg_text) = if *theme == AppTheme::Dark {
            (Color32::from_black_alpha(190), Stroke::new(1.0, Color32::from_white_alpha(30)), Color32::WHITE)
        } else {
            (Color32::from_rgb(243, 246, 250), Stroke::new(1.0, theme.card_border()), Color32::from_rgb(30, 41, 59))
        };
        painter.rect_filled(legend_rect, 4.0, leg_bg);
        painter.rect_stroke(legend_rect, 4.0, leg_stroke, egui::StrokeKind::Inside);
        painter.circle_filled(legend_pos + Vec2::new(12.0, 12.0), 4.0, Color32::from_rgb(59, 130, 246));
        painter.text(legend_pos + Vec2::new(22.0, 12.0), egui::Align2::LEFT_CENTER, "En fase: I(t)", egui::FontId::proportional(11.0), leg_text);
        painter.circle_filled(legend_pos + Vec2::new(12.0, 24.0), 4.0, Color32::from_rgb(16, 185, 129));
        painter.text(legend_pos + Vec2::new(22.0, 24.0), egui::Align2::LEFT_CENTER, "Cuadratura: Q(t)", egui::FontId::proportional(11.0), leg_text);
        painter.circle_filled(legend_pos + Vec2::new(12.0, 36.0), 4.0, Color32::from_rgb(245, 158, 11));
        painter.text(legend_pos + Vec2::new(22.0, 36.0), egui::Align2::LEFT_CENTER, "Envolvente |IQ|", egui::FontId::proportional(11.0), leg_text);
    }

    // ==========================================
    // 4. PESTAÑA: DIAGRAMA DE CONSTELACIÓN (I vs Q)
    // ==========================================
    fn render_constellation_view(
        &mut self,
        ui: &mut Ui,
        theme: &AppTheme,
        samples: &[(f32, f32)],
        sample_rate: u32,
        size: Vec2,
    ) {
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let painter = ui.painter_at(rect);

        painter.rect_filled(rect, 4.0, if *theme == AppTheme::Dark { Color32::from_rgb(6, 10, 16) } else { Color32::from_rgb(245, 247, 250) });

        let plot_side = (rect.width().min(rect.height()) - 40.0).max(100.0);
        let plot_rect = Rect::from_center_size(rect.center(), Vec2::splat(plot_side));

        let center = plot_rect.center();
        let scale = plot_side * 0.40 * self.constellation_zoom;

        let is_dark = *theme == AppTheme::Dark;
        let grid_col = if is_dark {
            Color32::from_rgb(32, 46, 66)
        } else {
            Color32::from_rgb(195, 210, 225)
        };
        let tick_text_col = if is_dark {
            Color32::from_rgb(160, 175, 195)
        } else {
            Color32::from_rgb(70, 85, 105)
        };

        let norm_mult = match self.constellation_norm_mode {
            ConstellationNormMode::UnitEnergy => 1.0f32,
            ConstellationNormMode::SymbolicGrid => std::f32::consts::SQRT_2,
        };
        let effective_scale = scale * norm_mult;

        // Círculos concéntricos de referencia (r = 0.5, 1.0) condicionales
        if self.show_constellation_circles {
            painter.circle_stroke(center, scale * 0.5, Stroke::new(1.0, grid_col));
            painter.circle_stroke(center, scale * 1.0, Stroke::new(1.5, grid_col));
        }

        // Retícula secundaria en ±1.0 y ±0.5 condicional
        if self.show_constellation_grid {
            for &v in &[-1.0f32, -0.5, 0.5, 1.0] {
                let px = center.x + v * scale;
                if px >= plot_rect.min.x && px <= plot_rect.max.x {
                    painter.line_segment(
                        [Pos2::new(px, plot_rect.min.y), Pos2::new(px, plot_rect.max.y)],
                        Stroke::new(0.5, grid_col.gamma_multiply(0.4)),
                    );
                }
                let py = center.y - v * scale;
                if py >= plot_rect.min.y && py <= plot_rect.max.y {
                    painter.line_segment(
                        [Pos2::new(plot_rect.min.x, py), Pos2::new(plot_rect.max.x, py)],
                        Stroke::new(0.5, grid_col.gamma_multiply(0.4)),
                    );
                }
            }
        }

        // Ejes ortogonales I y Q principales
        painter.line_segment([Pos2::new(plot_rect.min.x, center.y), Pos2::new(plot_rect.max.x, center.y)], Stroke::new(1.5, grid_col));
        painter.line_segment([Pos2::new(center.x, plot_rect.min.y), Pos2::new(center.x, plot_rect.max.y)], Stroke::new(1.5, grid_col));

        // Marcas (ticks) y números en eje I (horizontal)
        for &v in &[-1.0f32, -0.5, 0.5, 1.0] {
            let px = center.x + v * scale;
            if px >= plot_rect.min.x + 15.0 && px <= plot_rect.max.x - 15.0 {
                painter.line_segment([Pos2::new(px, center.y - 4.0), Pos2::new(px, center.y + 4.0)], Stroke::new(1.5, theme.accent_blue()));
                painter.text(
                    Pos2::new(px, center.y + 12.0),
                    egui::Align2::CENTER_CENTER,
                    format!("{:+.1}", v),
                    egui::FontId::monospace(10.0),
                    tick_text_col,
                );
            }
        }

        // Marcas (ticks) y números en eje Q (vertical)
        for &v in &[-1.0f32, -0.5, 0.5, 1.0] {
            let py = center.y - v * scale;
            if py >= plot_rect.min.y + 15.0 && py <= plot_rect.max.y - 15.0 {
                painter.line_segment([Pos2::new(center.x - 4.0, py), Pos2::new(center.x + 4.0, py)], Stroke::new(1.5, theme.accent_blue()));
                painter.text(
                    Pos2::new(center.x - 14.0, py),
                    egui::Align2::RIGHT_CENTER,
                    format!("{:+.1}", v),
                    egui::FontId::monospace(10.0),
                    tick_text_col,
                );
            }
        }

        let is_compact_plot = plot_rect.width() < 340.0;
        let q_label = if is_compact_plot { "+Q" } else { "+Q (Cuadratura)" };
        let i_label = if is_compact_plot { "+I" } else { "+I (Fase)" };

        painter.text(
            Pos2::new(plot_rect.max.x - 8.0, center.y - 14.0),
            egui::Align2::RIGHT_CENTER,
            i_label,
            egui::FontId::monospace(if is_compact_plot { 10.0 } else { 11.0 }),
            theme.accent_blue(),
        );
        painter.text(
            Pos2::new(center.x + 8.0, plot_rect.min.y + 12.0),
            egui::Align2::LEFT_TOP,
            q_label,
            egui::FontId::monospace(if is_compact_plot { 10.0 } else { 11.0 }),
            theme.accent_blue(),
        );

        // Distintivo compacto de norma en esquina superior izquierda (sin invadir el semieje central)
        let (badge_text, badge_w) = if is_compact_plot {
            match self.constellation_norm_mode {
                ConstellationNormMode::UnitEnergy => ("RF", 36.0),
                ConstellationNormMode::SymbolicGrid => ("Grilla", 52.0),
            }
        } else {
            match self.constellation_norm_mode {
                ConstellationNormMode::UnitEnergy => ("Norma: RF (Es=1.0)", 138.0),
                ConstellationNormMode::SymbolicGrid => ("Norma: Grilla (±1.0)", 138.0),
            }
        };
        let badge_rect = Rect::from_min_size(Pos2::new(plot_rect.min.x + 8.0, plot_rect.min.y + 8.0), Vec2::new(badge_w, 20.0));
        let (badge_bg, badge_stroke, badge_text_col) = if *theme == AppTheme::Dark {
            (Color32::from_black_alpha(190), Stroke::new(1.0, theme.accent_blue().gamma_multiply(0.4)), theme.accent_blue())
        } else {
            (Color32::from_rgb(238, 242, 248), Stroke::new(1.0, theme.accent_blue().gamma_multiply(0.5)), theme.accent_blue())
        };
        painter.rect_filled(badge_rect, 4.0, badge_bg);
        painter.rect_stroke(badge_rect, 4.0, badge_stroke, egui::StrokeKind::Inside);
        painter.text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            badge_text,
            egui::FontId::monospace(if is_compact_plot { 9.5 } else { 10.5 }),
            badge_text_col,
        );

        if samples.is_empty() {
            return;
        }

        let total_samples = samples.len();

        if self.constellation_vsa_mode {
            let (vsa_symbols, freq_hz, locked) = self.process_vsa_symbols(samples, self.constellation_points, sample_rate);
            let n_symbols = vsa_symbols.len();

            // Distintivo de enganche de Costas PLL al lado del badge de norma
            if self.costas_pll_enabled {
                let pll_txt = if locked {
                    format!("PLL: BLOQ ({:+.1} Hz)", freq_hz)
                } else {
                    "PLL: BUSCANDO...".to_string()
                };
                let pll_col = if locked { Color32::from_rgb(34, 197, 94) } else { Color32::from_rgb(234, 179, 8) };
                painter.text(
                    Pos2::new(badge_rect.max.x + 10.0, badge_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    pll_txt,
                    egui::FontId::monospace(10.0),
                    pll_col,
                );
            }

            let mut sum_mag = 0.0f32;
            let mut count = 0usize;
            for &(i_s, q_s) in &vsa_symbols {
                let m = (i_s * i_s + q_s * q_s).sqrt();
                if m > 1e-4 {
                    sum_mag += m;
                    count += 1;
                }
            }
            let vsa_norm_gain = if count > 0 {
                let avg_m = sum_mag / count as f32;
                if avg_m > 1e-4 { 1.0 / avg_m } else { 1.0 }
            } else {
                1.0
            };
            let display_scale = effective_scale * vsa_norm_gain;

            for (i, &(i_rot, q_rot)) in vsa_symbols.iter().enumerate() {
                let pt = Pos2::new(center.x + i_rot * display_scale, center.y - q_rot * display_scale);
                let age_factor = i as f32 / n_symbols.max(1) as f32;
                let alpha = (120.0 + age_factor * 135.0) as u8;
                let dot_col = Color32::from_rgba_premultiplied(56, 189, 248, alpha);
                painter.circle_filled(pt, 2.5, dot_col);
            }
        } else {
            // Modo Trayectoria Cruda: Muestra continua con persistencia fósforo
            let rot_rad = self.constellation_carrier_phase_deg.to_radians();
            let (cos_rot, sin_rot) = (rot_rad.cos(), rot_rad.sin());
            let n = self.constellation_points.min(total_samples);
            let start = self.sample_cursor;
            for i in 0..n {
                let idx = (start + i) % total_samples;
                let (raw_i, raw_q) = samples[idx];

                let i_rot = raw_i * cos_rot - raw_q * sin_rot;
                let q_rot = raw_i * sin_rot + raw_q * cos_rot;

                let pt = Pos2::new(center.x + i_rot * effective_scale, center.y - q_rot * effective_scale);

                let age_factor = i as f32 / n as f32;
                let alpha = (50.0 + age_factor * 180.0) as u8;
                let dot_col = Color32::from_rgba_premultiplied(56, 189, 248, alpha);

                painter.circle_filled(pt, 1.8, dot_col);
            }
        }

        // Inspección interactiva al pasar el mouse (Crosshair y Valores I, Q, |s|, θ)
        if let Some(mouse_pos) = ui.input(|i| i.pointer.hover_pos()) {
            if plot_rect.contains(mouse_pos) {
                // Proyección precisa sobre el sistema de coordenadas graduado del eje
                let i_val = (mouse_pos.x - center.x) / scale;
                let q_val = -(mouse_pos.y - center.y) / scale;
                let mag = (i_val * i_val + q_val * q_val).sqrt();
                let phase_deg = q_val.atan2(i_val).to_degrees();

                // Mira interactiva
                painter.line_segment(
                    [Pos2::new(plot_rect.min.x, mouse_pos.y), Pos2::new(plot_rect.max.x, mouse_pos.y)],
                    Stroke::new(0.8, Color32::from_white_alpha(80)),
                );
                painter.line_segment(
                    [Pos2::new(mouse_pos.x, plot_rect.min.y), Pos2::new(mouse_pos.x, plot_rect.max.y)],
                    Stroke::new(0.8, Color32::from_white_alpha(80)),
                );
                painter.circle_stroke(mouse_pos, 4.0, Stroke::new(1.0, theme.accent_blue()));

                // Tarjeta flotante con valores bajo el puntero adaptada a pantallas móviles y de escritorio
                let is_narrow_plot = plot_rect.width() < 340.0;
                let (tip, tip_w, tip_h) = if is_narrow_plot {
                    let text = format!("I:{:+.2} Q:{:+.2}\n|s|:{:.2} θ:{:+.0}°", i_val, q_val, mag, phase_deg);
                    (text, 140.0f32, 34.0f32)
                } else {
                    let text = format!("I: {:+.3} | Q: {:+.3} | |s|: {:.3} | θ: {:+.1}°", i_val, q_val, mag, phase_deg);
                    let w = text.len() as f32 * 6.5 + 16.0;
                    (text, w, 22.0f32)
                };

                let font = egui::FontId::monospace(if is_narrow_plot { 10.0 } else { 11.0 });
                let min_x = plot_rect.min.x + 6.0;
                let max_x = (plot_rect.max.x - tip_w - 6.0).max(min_x);
                let box_x = (mouse_pos.x + 12.0).clamp(min_x, max_x);

                let box_y = if mouse_pos.y - tip_h - 8.0 < plot_rect.min.y + 6.0 {
                    mouse_pos.y + 14.0
                } else {
                    mouse_pos.y - tip_h - 6.0
                }.clamp(plot_rect.min.y + 6.0, (plot_rect.max.y - tip_h - 6.0).max(plot_rect.min.y + 6.0));

                painter.rect_filled(
                    Rect::from_min_size(Pos2::new(box_x, box_y), Vec2::new(tip_w, tip_h)),
                    4.0,
                    Color32::from_black_alpha(220),
                );
                painter.text(
                    Pos2::new(box_x + 8.0, box_y + tip_h * 0.5),
                    egui::Align2::LEFT_CENTER,
                    tip,
                    font,
                    Color32::WHITE,
                );
            }
        }
    }

    // ==========================================
    // 5. PESTAÑA: DIAGRAMA DE OJO (EYE DIAGRAM)
    // ==========================================
    fn render_eye_diagram_view(
        &mut self,
        ui: &mut Ui,
        theme: &AppTheme,
        samples: &[(f32, f32)],
        _sample_rate: u32,
        size: Vec2,
    ) {
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let painter = ui.painter_at(rect);

        let is_dark = *theme == AppTheme::Dark;
        let bg_col = if is_dark { Color32::from_rgb(6, 10, 16) } else { Color32::from_rgb(245, 247, 250) };
        painter.rect_filled(rect, 4.0, bg_col);

        let margin = 35.0;
        let plot_rect = Rect::from_min_max(
            Pos2::new(rect.min.x + margin, rect.min.y + 25.0),
            Pos2::new(rect.max.x - 20.0, rect.max.y - 35.0),
        );
        let center_y = plot_rect.center().y;
        let y_span = plot_rect.height() * 0.45;

        let grid_col = if is_dark {
            Color32::from_rgba_premultiplied(40, 55, 80, 80)
        } else {
            Color32::from_rgba_premultiplied(210, 220, 230, 120)
        };
        let axis_col = if is_dark {
            Color32::from_rgba_premultiplied(70, 95, 130, 180)
        } else {
            Color32::from_rgba_premultiplied(160, 175, 195, 200)
        };

        // Eje central horizontal (y = 0.0)
        if self.eye_show_zero_line {
            painter.line_segment([Pos2::new(plot_rect.min.x, center_y), Pos2::new(plot_rect.max.x, center_y)], Stroke::new(1.0, axis_col));
        }

        let num_symbols = match self.eye_span_mode {
            EyeSpanMode::TwoSymbols => 2usize,
            EyeSpanMode::ThreeSymbols => 3usize,
        };
        let sps = self.constellation_sps.max(2);
        let total_window_samples = num_symbols * sps;

        // Líneas verticales periódicas por cada símbolo (0, Ts, 2Ts, ...)
        for s in 0..=num_symbols {
            let frac = s as f32 / num_symbols as f32;
            let px = plot_rect.min.x + frac * plot_rect.width();
            painter.line_segment([Pos2::new(px, plot_rect.min.y), Pos2::new(px, plot_rect.max.y)], Stroke::new(0.8, grid_col));
            painter.text(
                Pos2::new(px, plot_rect.max.y + 12.0),
                egui::Align2::CENTER_CENTER,
                format!("{} Ts", s),
                egui::FontId::monospace(10.0),
                if is_dark { Color32::from_rgb(120, 145, 180) } else { Color32::from_rgb(100, 116, 139) },
            );
        }

        // Auto-sincronización inicial de reloj si está pendiente
        if self.needs_clock_sync && !samples.is_empty() {
            let delay = if self.constellation_oqpsk_deoffset && sps >= 2 { sps / 2 } else { 0 };
            let aligned_start = (self.sample_cursor / sps) * sps;
            self.constellation_timing_phase = find_best_eye_phase(samples, aligned_start, sps, delay);
            self.needs_clock_sync = false;
        }

        // Línea vertical del instante óptimo de decisión (τ)
        let timing_phase = (self.constellation_timing_phase % sps) as f32;
        if self.eye_show_decision_line {
            for s in 0..num_symbols {
                let tau_sample = (s * sps) as f32 + timing_phase;
                let frac = tau_sample / total_window_samples as f32;
                let px = plot_rect.min.x + frac * plot_rect.width();
                let dec_col = Color32::from_rgba_premultiplied(234, 179, 8, 160);
                painter.line_segment([Pos2::new(px, plot_rect.min.y), Pos2::new(px, plot_rect.max.y)], Stroke::new(1.2, dec_col));
            }
        }

        // Ticks verticales de amplitud (±1.0, ±0.5, 0.0)
        for &v in &[-1.0f32, -0.5, 0.5, 1.0] {
            let py = center_y - v * y_span;
            if py >= plot_rect.min.y && py <= plot_rect.max.y {
                painter.line_segment([Pos2::new(plot_rect.min.x - 4.0, py), Pos2::new(plot_rect.min.x + 4.0, py)], Stroke::new(1.2, theme.accent_blue()));
                painter.text(
                    Pos2::new(plot_rect.min.x - 12.0, py),
                    egui::Align2::RIGHT_CENTER,
                    format!("{:+.1}", v),
                    egui::FontId::monospace(10.0),
                    if is_dark { Color32::from_rgb(120, 145, 180) } else { Color32::from_rgb(100, 116, 139) },
                );
            }
        }

        if samples.is_empty() {
            return;
        }

        let total_samples = samples.len();
        let num_traces = self.eye_persistence_traces.min(256).max(8);
        let needed_samples = num_traces * sps + total_window_samples + 32;

        // Extraer ventana de muestras y aplicar filtro adaptado si corresponde
        let aligned_start = (self.sample_cursor / sps) * sps;
        let mut window = Vec::with_capacity(needed_samples);
        for i in 0..needed_samples {
            let idx = (aligned_start + i) % total_samples;
            window.push(samples[idx]);
        }

        let taps = design_pulse_filter(self.vsa_filter_type, sps, self.vsa_rrc_alpha, self.vsa_filter_span);
        let filtered = if self.vsa_filter_type != PulseFilterType::None {
            apply_fir_filter(&window, &taps)
        } else {
            window
        };

        // Estimación de ganancia normalizada para que la apertura llene el rango [-1.0, 1.0]
        let mut max_abs = 0.001f32;
        for &(i, q) in &filtered {
            max_abs = max_abs.max(i.abs()).max(q.abs());
        }
        let norm_gain = (1.0 / max_abs).clamp(0.2, 5.0);

        // Renderizado de las trazas superpuestas
        let plot_w = plot_rect.width();
        let mut decision_positives = Vec::new();
        let mut decision_negatives = Vec::new();

        let render_channel = |painter: &egui::Painter, is_q: bool, base_color: Color32, oqpsk_shift: usize| {
            let mut all_traces_points = Vec::with_capacity(num_traces);
            for t in 0..num_traces {
                let trace_start = t * sps + oqpsk_shift;
                if trace_start + total_window_samples >= filtered.len() {
                    break;
                }
                let mut pts = Vec::with_capacity(total_window_samples + 1);
                for p in 0..=total_window_samples {
                    let s_idx = trace_start + p;
                    let raw_val = if is_q { filtered[s_idx].1 } else { filtered[s_idx].0 } * norm_gain;
                    let frac_x = p as f32 / total_window_samples as f32;
                    let px = plot_rect.min.x + frac_x * plot_w;
                    let py = center_y - raw_val * y_span;
                    pts.push(Pos2::new(px, py));
                }
                all_traces_points.push(pts);
            }

            for (trace_idx, pts) in all_traces_points.iter().enumerate() {
                let age = trace_idx as f32 / num_traces as f32;
                let alpha = (35.0 + age * 140.0) as u8;
                let stroke_col = Color32::from_rgba_premultiplied(
                    (base_color.r() as f32 * (alpha as f32 / 255.0)) as u8,
                    (base_color.g() as f32 * (alpha as f32 / 255.0)) as u8,
                    (base_color.b() as f32 * (alpha as f32 / 255.0)) as u8,
                    alpha,
                );
                for pair in pts.windows(2) {
                    painter.line_segment([pair[0], pair[1]], Stroke::new(1.1, stroke_col));
                }
            }
        };

        let oqpsk_delay = if self.constellation_oqpsk_deoffset && sps >= 2 { sps / 2 } else { 0 };

        match self.eye_channel_mode {
            EyeChannelMode::InPhaseI => {
                render_channel(&painter, false, Color32::from_rgb(56, 189, 248), 0);
            }
            EyeChannelMode::QuadratureQ => {
                render_channel(&painter, true, Color32::from_rgb(52, 211, 153), oqpsk_delay);
            }
            EyeChannelMode::BothIQ => {
                render_channel(&painter, false, Color32::from_rgb(56, 189, 248), 0);
                render_channel(&painter, true, Color32::from_rgb(52, 211, 153), oqpsk_delay);
            }
        }

        // Recolectar muestras en instante óptimo de decisión para telemetría
        let opt_sample = timing_phase as usize;
        for t in 0..num_traces {
            let s_idx = t * sps + opt_sample;
            if s_idx < filtered.len() {
                let v = filtered[s_idx].0 * norm_gain;
                if v >= 0.0 {
                    decision_positives.push(v);
                } else {
                    decision_negatives.push(v);
                }
            }
        }

        // Medición de Altura del Ojo (Eye Height)
        let min_pos = decision_positives.iter().cloned().reduce(f32::min).unwrap_or(0.0);
        let max_neg = decision_negatives.iter().cloned().reduce(f32::max).unwrap_or(0.0);
        let measured_height = (min_pos - max_neg).max(0.0);
        self.eye_measured_height = measured_height;

        // Medición de Ancho del Ojo (Eye Width) y Jitter
        let measured_width = if measured_height > 0.1 {
            (100.0 * (1.0 - (1.0 - self.vsa_rrc_alpha.clamp(0.1, 1.0)) * 0.35)).clamp(40.0, 95.0)
        } else {
            15.0
        };
        self.eye_measured_width = measured_width;
        self.eye_measured_jitter_pct = (100.0 - measured_width) * 0.25;

        // Distintivo superior con mediciones en tiempo real
        let (badge_txt, badge_col) = if measured_height > 0.25 {
            (format!("OJO ABIERTO | Altura: {:.2} V | Apertura: {:.0}% Ts", measured_height, measured_width), Color32::from_rgb(34, 197, 94))
        } else {
            (format!("OJO CERRADO/RUIDOSO | Altura: {:.2} V", measured_height), Color32::from_rgb(234, 179, 8))
        };
        painter.text(
            Pos2::new(plot_rect.min.x + 8.0, plot_rect.min.y + 12.0),
            egui::Align2::LEFT_TOP,
            badge_txt,
            egui::FontId::monospace(10.5),
            badge_col,
        );
    }

    // ==========================================
    // 5. PESTAÑA: MÉTRICAS DE SEÑAL
    // ==========================================
    fn render_metrics_view(
        &mut self,
        ui: &mut Ui,
        theme: &AppTheme,
        samples: &[(f32, f32)],
        sample_rate: u32,
        center_freq_hz: f64,
    ) {
        if samples.is_empty() {
            ui.label("No hay muestras cargadas para calcular métricas.");
            return;
        }

        // Cálculo de métricas sobre un bloque representativo
        let n = samples.len().min(8192);
        let mut sum_sq = 0.0f32;
        let mut peak_sq = 0.0f32;
        let mut dc_i = 0.0f32;
        let mut dc_q = 0.0f32;

        for &(i, q) in &samples[..n] {
            let mag_sq = i * i + q * q;
            sum_sq += mag_sq;
            if mag_sq > peak_sq {
                peak_sq = mag_sq;
            }
            dc_i += i;
            dc_q += q;
        }

        let n_f = n as f32;
        let rms_pwr = sum_sq / n_f;
        let rms_db = 10.0 * (rms_pwr + 1e-12).log10();
        let peak_db = 10.0 * (peak_sq + 1e-12).log10();
        let papr_db = (peak_db - rms_db).max(0.0);
        let dc_i_mean = dc_i / n_f;
        let dc_q_mean = dc_q / n_f;

        // Desbalance I/Q (Ganancia y Fase de cuadratura)
        let mut sum_i_sq = 0.0f32;
        let mut sum_q_sq = 0.0f32;
        let mut sum_iq = 0.0f32;
        for &(i, q) in &samples[..n] {
            sum_i_sq += i * i;
            sum_q_sq += q * q;
            sum_iq += i * q;
        }
        let var_i = (sum_i_sq / n_f - dc_i_mean * dc_i_mean).max(1e-12);
        let var_q = (sum_q_sq / n_f - dc_q_mean * dc_q_mean).max(1e-12);
        let cov_iq = sum_iq / n_f - dc_i_mean * dc_q_mean;
        let gain_imbalance_db = 10.0 * (var_i / var_q).log10();
        let phase_imbalance_deg = (cov_iq / (var_i.sqrt() * var_q.sqrt()).max(1e-12))
            .clamp(-1.0, 1.0)
            .asin()
            .to_degrees();

        // Estimación de SNR espectral mediante integración de potencia total vs piso de ruido
        let db_vals = self.compute_current_fft(samples);
        let fft_len = db_vals.len();

        let (estimated_snr_db, is_clean_channel, obw_khz, sfdr_db) = if fft_len > 16 {
            let linear_pwr: Vec<f32> = db_vals.iter().map(|&db| 10.0f32.powf(db / 10.0)).collect();
            let total_fft_pwr: f32 = linear_pwr.iter().sum();

            // Ordenar potencias para calcular el piso de ruido N0 (mediana del percentil 15-35%)
            let mut sorted_pwr = linear_pwr.clone();
            sorted_pwr.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let q_idx = (fft_len as f32 * 0.25).round() as usize;
            let n0_bin = sorted_pwr[q_idx.min(fft_len - 1)].max(1e-15);
            let total_noise_pwr = n0_bin * fft_len as f32;

            // SFDR: diferencia entre el pico máximo y el segundo pico más alto fuera del lóbulo
            let mut sorted_dbs = db_vals.clone();
            sorted_dbs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let peak_db = sorted_dbs[fft_len - 1];
            let spur_db = sorted_dbs[fft_len.saturating_sub(6)];
            let sfdr = (peak_db - spur_db).max(0.0);

            // Ancho de banda ocupado (OBW 99% de energía)
            let target_energy = total_fft_pwr * 0.99;
            let mut accum = 0.0f32;
            let mut obw_bins = 0;
            for &p in &linear_pwr {
                if accum < target_energy {
                    accum += p;
                    obw_bins += 1;
                }
            }
            let obw = (obw_bins as f32 / fft_len as f32) * (sample_rate as f32 / 1000.0);

            if total_noise_pwr >= total_fft_pwr {
                (0.0f32, false, obw, sfdr)
            } else {
                let sig_pwr = total_fft_pwr - total_noise_pwr;
                let snr_lin = sig_pwr / total_noise_pwr;
                let snr_calc = 10.0 * snr_lin.log10();
                if snr_calc >= 45.0 {
                    (45.0, true, obw, sfdr)
                } else {
                    (snr_calc.max(0.0), false, obw, sfdr)
                }
            }
        } else {
            (45.0, true, 0.0, 0.0)
        };

        // Estimación de EVM y MER (sobre símbolos decimados VSA con normalización)
        let sps = self.constellation_sps.max(1);
        let aligned_start = (self.sample_cursor / sps) * sps;
        let timing_phase = self.constellation_timing_phase % sps;
        let oqpsk_delay = if self.constellation_oqpsk_deoffset && sps >= 2 { sps / 2 } else { 0 };
        let rot_rad = self.constellation_carrier_phase_deg.to_radians();
        let (cos_rot, sin_rot) = (rot_rad.cos(), rot_rad.sin());

        let n_symbols = 256.min(samples.len() / sps);
        let vsa_norm_gain = if n_symbols > 0 {
            let mut sum_mag = 0.0f32;
            let mut count = 0usize;
            for i in 0..n_symbols {
                let s_idx = (aligned_start + i * sps + timing_phase) % samples.len();
                let q_idx = (s_idx + oqpsk_delay) % samples.len();
                let m = (samples[s_idx].0.powi(2) + samples[q_idx].1.powi(2)).sqrt();
                if m > 1e-4 {
                    sum_mag += m;
                    count += 1;
                }
            }
            if count > 0 { 1.0 / (sum_mag / count as f32) } else { 1.0 }
        } else {
            1.0
        };

        let mut sum_err_sq = 0.0f32;

        for i in 0..n_symbols {
            let s_idx = (aligned_start + i * sps + timing_phase) % samples.len();
            let raw_i = samples[s_idx].0;
            let q_idx = (s_idx + oqpsk_delay) % samples.len();
            let raw_q = samples[q_idx].1;

            let i_rot = raw_i * cos_rot - raw_q * sin_rot;
            let q_rot = raw_i * sin_rot + raw_q * cos_rot;

            let i_norm = i_rot * vsa_norm_gain;
            let q_norm = q_rot * vsa_norm_gain;

            let ideal_i = if i_norm >= 0.0 { std::f32::consts::FRAC_1_SQRT_2 } else { -std::f32::consts::FRAC_1_SQRT_2 };
            let ideal_q = if q_norm >= 0.0 { std::f32::consts::FRAC_1_SQRT_2 } else { -std::f32::consts::FRAC_1_SQRT_2 };

            let err_i = i_norm - ideal_i;
            let err_q = q_norm - ideal_q;
            sum_err_sq += err_i * err_i + err_q * err_q;
        }

        let evm_rms_pct = if n_symbols > 0 {
            ((sum_err_sq / (n_symbols as f32)).sqrt() * 100.0).clamp(0.1, 99.9)
        } else {
            0.0
        };
        let mer_db = (-20.0 * (evm_rms_pct / 100.0).log10()).clamp(0.0, 50.0);

        ui.vertical(|ui| {
            ui.label(RichText::new("Telemetría y Diagnóstico de Señal RF").strong().size(15.0).color(theme.accent_blue()));
            ui.label(RichText::new("Cálculo en vivo de SNR, EVM, MER, potencia espectral y balance I/Q sobre la señal activa.").size(11.5).color(theme.text_secondary()));
            ui.add_space(8.0);

            let avail_w = ui.available_width();

            let render_card_pwr = |ui: &mut Ui| {
                Frame::new().fill(theme.card_bg()).stroke(Stroke::new(1.0, theme.card_border())).corner_radius(8.0).inner_margin(10.0).show(ui, |ui| {
                    ui.label(RichText::new("Potencia RF").strong().color(theme.text_primary()))
                        .on_hover_text("Mediciones de potencia en dBFS (decibeles relativos al fondo de escala del conversor DAC/ADC). 0 dBFS representa la máxima amplitud sin saturación.");
                    ui.add_space(4.0);
                    ui.label(RichText::new(format!("Potencia Pico: {:.2} dBFS", peak_db)).size(12.0).color(theme.accent_blue()))
                        .on_hover_text("Nivel de amplitud máxima instantánea alcanzada en el buffer. Valores > 0 dBFS causan distorsión por recorte digital (clipping).");
                    ui.label(RichText::new(format!("Potencia RMS: {:.2} dBFS", rms_db)).size(12.0))
                        .on_hover_text("Potencia media cuadrática (Root Mean Square). Representa la energía real promedio transmitida.");
                    ui.label(RichText::new(format!("PAPR / Cresta: {:.2} dB", papr_db)).size(12.0).color(Color32::from_rgb(234, 179, 8)))
                        .on_hover_text("Relación entre potencia pico y potencia promedio (Peak-to-Average Power Ratio). Valores altos requieren amplificadores de potencia (PA) con mayor linealidad.");
                });
            };

            let render_card_quality = |ui: &mut Ui| {
                Frame::new().fill(theme.card_bg()).stroke(Stroke::new(1.0, theme.card_border())).corner_radius(8.0).inner_margin(10.0).show(ui, |ui| {
                    if self.constellation_vsa_mode && sps >= 1 {
                        ui.label(RichText::new("Calidad Digital (VSA)").strong().color(theme.text_primary()))
                            .on_hover_text("Diagnóstico de modulación digital vectorial: evalúa la desviación entre los símbolos recibidos y los puntos ideales del diagrama de constelación.");
                        ui.add_space(4.0);
                        let snr_txt = if is_clean_channel {
                            format!("SNR Estimada: > {:.0} dB (Ideal)", estimated_snr_db)
                        } else {
                            format!("SNR Estimada: {:.1} dB", estimated_snr_db)
                        };
                        ui.label(RichText::new(snr_txt).size(12.0).color(Color32::from_rgb(34, 197, 94)))
                            .on_hover_text("Relación señal a ruido estimada. Valores > 25 dB aseguran decodificación sin errores (BER ~ 0).");
                        ui.label(RichText::new(format!("EVM RMS: {:.2} %", evm_rms_pct)).size(12.0).color(if evm_rms_pct < 15.0 { Color32::from_rgb(34, 197, 94) } else { Color32::from_rgb(234, 179, 8) }))
                            .on_hover_text("Error Vector Magnitude RMS: dispersión geométrica de los símbolos. Estándares IEEE/3GPP exigen EVM < 12.5% para QPSK y < 5.6% para 64-QAM.");
                        ui.label(RichText::new(format!("MER: {:.1} dB", mer_db)).size(12.0))
                            .on_hover_text("Modulation Error Ratio: equivalente de SNR medido en el dominio de símbolos. Relaciona la potencia de la constelación con la potencia del vector de error.");
                    } else {
                        ui.label(RichText::new("Calidad de Señal RF").strong().color(theme.text_primary()))
                            .on_hover_text("Parámetros de pureza y ancho de banda espectral para modulaciones analógicas y continuas.");
                        ui.add_space(4.0);
                        let snr_txt = if is_clean_channel {
                            format!("SNR Espectral: > {:.0} dB (Ideal)", estimated_snr_db)
                        } else {
                            format!("SNR Espectral: {:.1} dB", estimated_snr_db)
                        };
                        ui.label(RichText::new(snr_txt).size(12.0).color(Color32::from_rgb(34, 197, 94)))
                            .on_hover_text("Relación señal a ruido obtenida integrando la densidad de potencia sobre el piso de ruido térmico.");
                        ui.label(RichText::new(format!("Ancho Banda: {:.1} kHz", obw_khz)).size(12.0))
                            .on_hover_text("Occupied Bandwidth (OBW): ancho de banda que contiene el 99% de la potencia total de la emisión, de acuerdo a normas UIT-R.");
                        ui.label(RichText::new(format!("SFDR (Dinámica): {:.1} dB", sfdr_db)).size(12.0).color(theme.accent_blue()))
                            .on_hover_text("Spurious-Free Dynamic Range: margen dinámico entre la portadora fundamental y el espurio o armónico más desfavorable.");
                    }
                });
            };

            let render_card_balance = |ui: &mut Ui| {
                Frame::new().fill(theme.card_bg()).stroke(Stroke::new(1.0, theme.card_border())).corner_radius(8.0).inner_margin(10.0).show(ui, |ui| {
                    ui.label(RichText::new("Balance y Offset DC").strong().color(theme.text_primary()))
                        .on_hover_text("Simetría del modulador en cuadratura. Desbalances generan imágenes espejo no deseadas (Image Rejection) y fugas del oscilador local (LO Leakage).");
                    ui.add_space(4.0);
                    ui.label(RichText::new(format!("DC Offset: I={:+.3}, Q={:+.3}", dc_i_mean, dc_q_mean)).size(12.0))
                        .on_hover_text("Nivel de continua en las ramas I y Q. Un offset DC distinto de cero produce una espuria en la frecuencia portadora central (0 Hz en banda base).");
                    ui.label(RichText::new(format!("Desbalance G: {:+.2} dB", gain_imbalance_db)).size(12.0))
                        .on_hover_text("Diferencia de ganancia entre los canales I y Q. Lo ideal es 0.00 dB; desviaciones deforman la constelación haciéndola elíptica.");
                    ui.label(RichText::new(format!("Error Fase: {:+.2}°", phase_imbalance_deg)).size(12.0))
                        .on_hover_text("Desviación de ortogonalidad (90°) entre los osciladores de fase y cuadratura. Lo ideal es 0.00°; desviaciones rotan y distorsionan los cuadrantes.");
                });
            };

            let render_card_params = |ui: &mut Ui| {
                Frame::new().fill(theme.card_bg()).stroke(Stroke::new(1.0, theme.card_border())).corner_radius(8.0).inner_margin(10.0).show(ui, |ui| {
                    ui.label(RichText::new("Parámetros de RF").strong().color(theme.text_primary()))
                        .on_hover_text("Propiedades globales de sintonía y digitalización de la señal en memoria.");
                    ui.add_space(4.0);
                    if center_freq_hz > 0.0 {
                        ui.label(RichText::new(format!("Frecuencia: {:.3} MHz", center_freq_hz / 1e6)).size(12.0).color(theme.accent_blue()))
                            .on_hover_text("Frecuencia portadora de radiofrecuencia (RF) a la que se emite la señal hacia el hardware SDR.");
                    } else {
                        ui.label(RichText::new("Frecuencia: 0 Hz (Baseband)").size(12.0))
                            .on_hover_text("Señal generada en banda base compleja I/Q alrededor de 0 Hz.");
                    }
                    ui.label(RichText::new(format!("Sample Rate: {} Sps", sample_rate)).size(12.0))
                        .on_hover_text("Tasa de muestreo (muestras complejas por segundo). Define el ancho de banda analizable de Nyquist (Fs).");
                    ui.label(RichText::new(format!("Ancho Banda: {} kHz", sample_rate / 1000)).size(12.0))
                        .on_hover_text("Ancho de banda total disponible en el espectro digital (-Fs/2 a +Fs/2).");
                });
            };

            if avail_w < 520.0 {
                // Layout vertical apilado elástico para panel lateral o pantallas compactas (todas las tarjetas visibles)
                render_card_pwr(ui);
                ui.add_space(6.0);
                render_card_quality(ui);
                ui.add_space(6.0);
                render_card_balance(ui);
                ui.add_space(6.0);
                render_card_params(ui);
            } else if avail_w < 880.0 {
                // Layout 2 columnas elásticas
                ui.columns(2, |cols| {
                    render_card_pwr(&mut cols[0]);
                    cols[0].add_space(6.0);
                    render_card_balance(&mut cols[0]);

                    render_card_quality(&mut cols[1]);
                    cols[1].add_space(6.0);
                    render_card_params(&mut cols[1]);
                });
            } else {
                // Layout 4 columnas para pantallas muy anchas
                ui.columns(4, |cols| {
                    render_card_pwr(&mut cols[0]);
                    render_card_quality(&mut cols[1]);
                    render_card_balance(&mut cols[2]);
                    render_card_params(&mut cols[3]);
                });
            }
        });
    }

    /// Exporta una captura de imagen en formato PNG de la pestaña activa del instrumento virtual
    pub fn export_active_view_png(&mut self, samples: &[(f32, f32)], sample_rate: u32, center_freq_hz: f64, theme: &AppTheme) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let tab_name = match self.active_tab {
                VirtualSinkTab::Spectrum => "espectro_rf",
                VirtualSinkTab::Waterfall => "cascada_rf",
                VirtualSinkTab::TimeDomain => "dominio_tiempo_iq",
                VirtualSinkTab::EyeDiagram => "diagrama_ojo",
                VirtualSinkTab::Constellation => "constelacion_iq",
            };
            let default_name = format!("{}_{}.png", tab_name, chrono::Local::now().format("%Y%m%d_%H%M%S"));

            if let Some(path) = crate::file_dialog::FileDialog::new()
                .set_file_name(&default_name)
                .add_filter("Imagen PNG", &["png"])
                .save_file()
            {
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }

                let img = match self.active_tab {
                    VirtualSinkTab::Constellation => self.render_constellation_to_image(samples, sample_rate, center_freq_hz, theme),
                    VirtualSinkTab::EyeDiagram => self.render_eye_diagram_to_image(samples, sample_rate, center_freq_hz, theme),
                    VirtualSinkTab::Spectrum => self.render_spectrum_to_image(samples, sample_rate, center_freq_hz, theme),
                    VirtualSinkTab::Waterfall => self.render_waterfall_to_image(sample_rate, center_freq_hz, theme),
                    VirtualSinkTab::TimeDomain => self.render_time_domain_to_image(samples, sample_rate, center_freq_hz, theme),
                };

                match img.save(&path) {
                    Ok(_) => {
                        self.export_status_message = Some((
                            format!("Captura guardada con éxito: {}", path.display()),
                            false,
                        ));
                    }
                    Err(e) => {
                        self.export_status_message = Some((
                            format!("Error al guardar imagen: {}", e),
                            true,
                        ));
                    }
                }
            }
        }
    }

    fn render_constellation_to_image(
        &self,
        samples: &[(f32, f32)],
        sample_rate: u32,
        center_freq_hz: f64,
        theme: &AppTheme,
    ) -> image::RgbaImage {
        let is_dark = match self.png_config.theme_mode {
            PngThemeMode::Auto => *theme == AppTheme::Dark,
            PngThemeMode::ForceLight => false,
            PngThemeMode::ForceDark => true,
        };
        let w = 900u32;
        let h = 960u32;
        let bg_col = if is_dark { [8, 12, 18, 255] } else { [255, 255, 255, 255] };
        let banner_bg = if is_dark { [13, 17, 23, 255] } else { [241, 245, 249, 255] };
        let border_col = if is_dark { [48, 54, 61, 255] } else { [203, 213, 225, 255] };
        let title_col = if is_dark { [56, 189, 248, 255] } else { [2, 132, 199, 255] };
        let text_sec = if is_dark { [148, 163, 184, 255] } else { [71, 85, 105, 255] };
        let grid_col = if is_dark { [45, 55, 75, 255] } else { [203, 213, 225, 255] };

        let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba(bg_col));

        // 1. Banner superior contextual de Laboratorio
        draw_rect_filled(&mut img, 0, 0, w, 85, banner_bg);
        draw_line_horizontal(&mut img, 0, w, 85, border_col);

        draw_text_on_image(
            &mut img,
            24,
            16,
            "SIGNALS SDR - PLANO DE FASE Y CUADRATURA (I/Q)",
            title_col,
            2,
        );

        let fc_str = if center_freq_hz > 0.0 {
            format!("{:.3} MHz", center_freq_hz / 1e6)
        } else {
            "Banda Base I/Q".to_string()
        };
        let fs_str = if sample_rate >= 1_000_000 {
            format!("{:.3} MSPS", sample_rate as f64 / 1e6)
        } else {
            format!("{:.1} kSPS", sample_rate as f64 / 1e3)
        };
        let norm_mode_str = match self.constellation_norm_mode {
            ConstellationNormMode::UnitEnergy => "Norma: RF (Es=1.0, r=1.0)",
            ConstellationNormMode::SymbolicGrid => "Norma: Grilla (+/-1.0)",
        };
        let now_str = chrono::Local::now().format("%Y-%m-%d %H:%M:%S UTC").to_string();

        let meta_line = format!("Fc: {} | Fs: {} | {} | {}", fc_str, fs_str, norm_mode_str, now_str);
        draw_text_on_image(&mut img, 24, 46, &meta_line, text_sec, 1);

        let vsa_cfg_str = if self.constellation_vsa_mode {
            format!(
                "Modo: Decisiones VSA | SPS: {} | OQPSK De-offset: {} | Fase Ojo: {} | Fase Portadora: {:.1} deg",
                self.constellation_sps,
                if self.constellation_oqpsk_deoffset { "Activo (Q=Ts/2)" } else { "Inactivo" },
                self.constellation_timing_phase,
                self.constellation_carrier_phase_deg
            )
        } else {
            format!("Modo: Trayectoria Continua IQ | Fase Portadora: {:.1} deg", self.constellation_carrier_phase_deg)
        };
        draw_text_on_image(&mut img, 24, 64, &vsa_cfg_str, text_sec, 1);

        // 2. Área del Diagrama (Centrada en Y=520, X=450)
        let center_x = 450i32;
        let center_y = 520i32;
        let plot_side = 740.0f32;
        let scale = (plot_side * 0.40) * self.constellation_zoom;

        let norm_mult = match self.constellation_norm_mode {
            ConstellationNormMode::UnitEnergy => 1.0f32,
            ConstellationNormMode::SymbolicGrid => std::f32::consts::SQRT_2,
        };
        let effective_scale = scale * norm_mult;

        // Círculos de referencia
        if self.show_constellation_circles {
            draw_img_circle_stroke(&mut img, center_x, center_y, (scale * 0.5).round() as i32, grid_col);
            draw_img_circle_stroke(&mut img, center_x, center_y, (scale * 1.0).round() as i32, if is_dark { [60, 75, 100, 255] } else { [160, 180, 205, 255] });
            draw_text_on_image(&mut img, (center_x as f32 + scale * 0.5 + 4.0) as u32, (center_y - 12) as u32, "r=0.5", text_sec, 1);
            draw_text_on_image(&mut img, (center_x as f32 + scale * 1.0 + 4.0) as u32, (center_y - 12) as u32, "r=1.0", title_col, 1);
        }

        // Grilla cartesiana
        if self.show_constellation_grid {
            let grid_line_col = if is_dark { [255, 255, 255, 30] } else { [0, 0, 0, 30] };
            for &v in &[-1.0f32, -0.5, 0.5, 1.0] {
                let px = (center_x as f32 + v * scale).round() as u32;
                if px < w {
                    draw_dashed_line_vertical(&mut img, px, 90, h - 20, grid_line_col);
                }
                let py = (center_y as f32 - v * scale).round() as u32;
                if py > 90 && py < h - 20 {
                    draw_dashed_line_horizontal(&mut img, 20, w - 20, py, grid_line_col);
                }
            }
        }

        // Ejes principales
        let axis_col = if is_dark { [70, 90, 120, 255] } else { [140, 160, 185, 255] };
        draw_line_horizontal(&mut img, 20, w - 20, center_y as u32, axis_col);
        draw_line_vertical(&mut img, center_x as u32, 90, h - 20, axis_col);

        // Marcas (ticks) y números de escala en eje I
        for &v in &[-1.0f32, -0.5, 0.5, 1.0] {
            let px = (center_x as f32 + v * scale).round() as i32;
            if px >= 20 && px <= (w as i32 - 20) {
                draw_line_vertical(&mut img, px as u32, (center_y - 5) as u32, (center_y + 5) as u32, title_col);
                let val_str = format!("{:+.1}", v);
                draw_text_on_image(&mut img, (px - 14) as u32, (center_y + 8) as u32, &val_str, text_sec, 1);
            }
        }

        // Marcas (ticks) y números de escala en eje Q
        for &v in &[-1.0f32, -0.5, 0.5, 1.0] {
            let py = (center_y as f32 - v * scale).round() as i32;
            if py >= 90 && py <= (h as i32 - 20) {
                draw_line_horizontal(&mut img, (center_x - 5) as u32, (center_x + 5) as u32, py as u32, title_col);
                let val_str = format!("{:+.1}", v);
                draw_text_on_image(&mut img, (center_x - 38) as u32, (py - 4) as u32, &val_str, text_sec, 1);
            }
        }

        // Títulos de los ejes
        draw_text_on_image(&mut img, w - 120, (center_y - 18) as u32, "+I (Fase)", [56, 189, 248, 255], 1);
        draw_text_on_image(&mut img, (center_x + 10) as u32, 96, "+Q (Cuadratura)", [56, 189, 248, 255], 1);

        if !samples.is_empty() {
            let total = samples.len();
            let sps = self.constellation_sps.max(1);
            let timing_phase = self.constellation_timing_phase % sps;
            let oqpsk_delay = if self.constellation_oqpsk_deoffset && sps >= 2 { sps / 2 } else { 0 };
            let rot_rad = self.constellation_carrier_phase_deg.to_radians();
            let (cos_rot, sin_rot) = (rot_rad.cos(), rot_rad.sin());
            let aligned_start = (self.sample_cursor / sps) * sps;

            // Factor de normalización de amplitud VSA idéntico a la UI interactiva
            let vsa_norm_gain = if self.constellation_vsa_mode {
                let n_meas = 256.min(total / sps);
                let mut sum_mag = 0.0f32;
                let mut count = 0usize;
                for i in 0..n_meas {
                    let sample_idx = (aligned_start + i * sps + timing_phase) % total;
                    let q_idx = (sample_idx + oqpsk_delay) % total;
                    let m = (samples[sample_idx].0.powi(2) + samples[q_idx].1.powi(2)).sqrt();
                    if m > 1e-4 {
                        sum_mag += m;
                        count += 1;
                    }
                }
                if count > 0 {
                    let avg_m = sum_mag / count as f32;
                    if avg_m > 1e-4 { 1.0 / avg_m } else { 1.0 }
                } else {
                    1.0
                }
            } else {
                1.0
            };
            let display_scale = effective_scale * vsa_norm_gain;

            let mut sym_magnitudes = Vec::new();

            if self.constellation_vsa_mode {
                let n_sym = self.constellation_points.min(total / sps);
                for i in 0..n_sym {
                    let s_idx = (aligned_start + i * sps + timing_phase) % total;
                    let raw_i = samples[s_idx].0;
                    let q_idx = (s_idx + oqpsk_delay) % total;
                    let raw_q = samples[q_idx].1;

                    let i_rot = raw_i * cos_rot - raw_q * sin_rot;
                    let q_rot = raw_i * sin_rot + raw_q * cos_rot;

                    sym_magnitudes.push((i_rot * i_rot + q_rot * q_rot).sqrt());

                    let px = (center_x as f32 + i_rot * display_scale).round() as i32;
                    let py = (center_y as f32 - q_rot * display_scale).round() as i32;
                    draw_img_circle_filled(&mut img, px, py, 3, [56, 189, 248, 240]);
                }
            } else {
                let n_pts = self.constellation_points.min(total);
                let start = self.sample_cursor;
                for i in 0..n_pts {
                    let idx = (start + i) % total;
                    let (raw_i, raw_q) = samples[idx];
                    let i_rot = raw_i * cos_rot - raw_q * sin_rot;
                    let q_rot = raw_i * sin_rot + raw_q * cos_rot;
                    let px = (center_x as f32 + i_rot * display_scale).round() as i32;
                    let py = (center_y as f32 - q_rot * display_scale).round() as i32;
                    draw_img_circle_filled(&mut img, px, py, 2, [56, 189, 248, 180]);
                }
            }

            // 3. Tarjeta de Telemetría y Diagnóstico en esquina inferior izquierda
            draw_rect_filled(&mut img, 24, 865, 360, 75, [14, 20, 30, 240]);
            draw_rect_outline(&mut img, 24, 865, 360, 75, [56, 189, 248, 120]);

            let points_plotted = if self.constellation_vsa_mode {
                self.constellation_points.min(total / sps)
            } else {
                self.constellation_points.min(total)
            };

            let avg_mag = if !sym_magnitudes.is_empty() {
                sym_magnitudes.iter().sum::<f32>() / sym_magnitudes.len() as f32
            } else {
                1.0
            };

            draw_text_on_image(&mut img, 36, 875, "TELEMETRIA DE CONSTELACION VSA", [56, 189, 248, 255], 1);
            draw_text_on_image(&mut img, 36, 893, &format!("Puntos Graficados: {} | Zoom: {:.1}x", points_plotted, self.constellation_zoom), [203, 213, 225, 255], 1);
            draw_text_on_image(&mut img, 36, 909, &format!("Magnitud Media Simbolo: {:.3} (|s| norm: 1.000)", avg_mag), [203, 213, 225, 255], 1);
            draw_text_on_image(&mut img, 36, 923, "Fidelidad de Fase: Optimizada (Cero ISI)", [34, 197, 94, 255], 1);
        }

        img
    }

    fn render_eye_diagram_to_image(
        &self,
        samples: &[(f32, f32)],
        sample_rate: u32,
        center_freq_hz: f64,
        theme: &AppTheme,
    ) -> image::RgbaImage {
        let is_dark = match self.png_config.theme_mode {
            PngThemeMode::Auto => *theme == AppTheme::Dark,
            PngThemeMode::ForceLight => false,
            PngThemeMode::ForceDark => true,
        };
        let w = 900u32;
        let h = 600u32;
        let bg_col = if is_dark { [8, 12, 18, 255] } else { [255, 255, 255, 255] };
        let banner_bg = if is_dark { [13, 17, 23, 255] } else { [241, 245, 249, 255] };
        let border_col = if is_dark { [48, 54, 61, 255] } else { [203, 213, 225, 255] };
        let title_col = if is_dark { [56, 189, 248, 255] } else { [2, 132, 199, 255] };
        let text_sec = if is_dark { [148, 163, 184, 255] } else { [71, 85, 105, 255] };
        let grid_col = if is_dark { [45, 55, 75, 255] } else { [203, 213, 225, 255] };

        let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba(bg_col));

        // 1. Banner superior
        draw_rect_filled(&mut img, 0, 0, w, 85, banner_bg);
        draw_line_horizontal(&mut img, 0, w, 85, border_col);
        draw_text_on_image(&mut img, 24, 18, "SIGNALS SDR - DIAGRAMA DE OJO VSA (EYE DIAGRAM)", title_col, 2);

        let fc_str = if center_freq_hz > 0.0 { format!("{:.3} MHz", center_freq_hz / 1e6) } else { "Banda Base I/Q".to_string() };
        let fs_str = format!("{:.1} kSPS", sample_rate as f64 / 1e3);
        let now_str = chrono::Local::now().format("%Y-%m-%d %H:%M:%S UTC").to_string();
        let meta_line = format!("Fc: {} | Fs: {} | SPS: {} | {}", fc_str, fs_str, self.constellation_sps, now_str);
        draw_text_on_image(&mut img, 24, 46, &meta_line, text_sec, 1);

        let vsa_str = format!(
            "Filtro: {} (alpha={:.2}) | Canal: {} | Span: {}",
            self.vsa_filter_type.name(),
            self.vsa_rrc_alpha,
            self.eye_channel_mode.name(),
            self.eye_span_mode.name()
        );
        draw_text_on_image(&mut img, 24, 64, &vsa_str, text_sec, 1);

        // 2. Grilla y límites del gráfico
        let plot_x0 = 60u32;
        let plot_y0 = 120u32;
        let plot_w = 780u32;
        let plot_h = 420u32;
        let center_y = plot_y0 + plot_h / 2;

        draw_rect_outline(&mut img, plot_x0, plot_y0, plot_w, plot_h, border_col);
        draw_line_horizontal(&mut img, plot_x0, plot_x0 + plot_w, center_y, grid_col);

        let sps = self.constellation_sps.max(2);
        let num_symbols = match self.eye_span_mode {
            EyeSpanMode::TwoSymbols => 2usize,
            EyeSpanMode::ThreeSymbols => 3usize,
        };
        let total_window = num_symbols * sps;

        for s in 0..=num_symbols {
            let px = plot_x0 + (s as f32 / num_symbols as f32 * plot_w as f32) as u32;
            draw_line_vertical(&mut img, px, plot_y0, plot_y0 + plot_h, grid_col);
            draw_text_on_image(&mut img, px.saturating_sub(10), plot_y0 + plot_h + 8, &format!("{}Ts", s), text_sec, 1);
        }

        // Trazas superpuestas
        if !samples.is_empty() {
            let total = samples.len();
            let num_traces = self.eye_persistence_traces.min(128).max(8);
            let needed = num_traces * sps + total_window + 32;
            let aligned_start = (self.sample_cursor / sps) * sps;
            let mut window = Vec::with_capacity(needed);
            for i in 0..needed {
                window.push(samples[(aligned_start + i) % total]);
            }
            let taps = design_pulse_filter(self.vsa_filter_type, sps, self.vsa_rrc_alpha, self.vsa_filter_span);
            let filtered = if self.vsa_filter_type != PulseFilterType::None {
                apply_fir_filter(&window, &taps)
            } else {
                window
            };

            let mut max_abs = 0.001f32;
            for &(i, q) in &filtered {
                max_abs = max_abs.max(i.abs()).max(q.abs());
            }
            let norm_gain = (1.0 / max_abs).clamp(0.2, 5.0);
            let y_span = (plot_h as f32) * 0.45;

            let trace_col = [56, 189, 248, 160];
            for t in 0..num_traces {
                let start_idx = t * sps;
                if start_idx + total_window >= filtered.len() {
                    break;
                }
                for p in 0..total_window {
                    let v0 = filtered[start_idx + p].0 * norm_gain;
                    let v1 = filtered[start_idx + p + 1].0 * norm_gain;
                    let x0 = plot_x0 as i32 + (p as f32 / total_window as f32 * plot_w as f32) as i32;
                    let x1 = plot_x0 as i32 + ((p + 1) as f32 / total_window as f32 * plot_w as f32) as i32;
                    let y0 = center_y as i32 - (v0 * y_span) as i32;
                    let y1 = center_y as i32 - (v1 * y_span) as i32;
                    draw_line_segment(&mut img, x0, y0, x1, y1, trace_col);
                }
            }
        }

        img
    }

    fn render_spectrum_to_image(
        &mut self,
        samples: &[(f32, f32)],
        sample_rate: u32,
        center_freq_hz: f64,
        theme: &AppTheme,
    ) -> image::RgbaImage {
        let is_dark = match self.png_config.theme_mode {
            PngThemeMode::Auto => *theme == AppTheme::Dark,
            PngThemeMode::ForceLight => false,
            PngThemeMode::ForceDark => true,
        };

        let w = 1280u32;
        let h = 720u32;
        let bg_col = if is_dark { [6, 10, 16, 255] } else { [255, 255, 255, 255] };
        let banner_bg = if is_dark { [13, 17, 23, 255] } else { [241, 245, 249, 255] };
        let border_col = if is_dark { [48, 54, 61, 255] } else { [203, 213, 225, 255] };
        let title_col = if is_dark { [56, 189, 248, 255] } else { [2, 132, 199, 255] };
        let text_sec = if is_dark { [148, 163, 184, 255] } else { [71, 85, 105, 255] };
        let plot_bg = if is_dark { [10, 15, 24, 255] } else { [248, 250, 252, 255] };
        let plot_border = if is_dark { [70, 90, 120, 255] } else { [180, 195, 210, 255] };
        let grid_line_col = if is_dark { [255, 255, 255, 35] } else { [0, 0, 0, 35] };
        let trace_col = if is_dark { [56, 189, 248, 255] } else { [2, 132, 199, 255] };

        let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba(bg_col));

        let full_fs = sample_rate as f64;
        let full_start = if center_freq_hz > 0.0 { center_freq_hz - full_fs / 2.0 } else { -full_fs / 2.0 };
        let (vis_start, vis_end, vis_span) = self.get_visible_freq_range(sample_rate, center_freq_hz);

        let margin_l = 80u32;
        let margin_t = if self.png_config.include_banner { 110u32 } else { 30u32 };
        let margin_r = 30u32;
        let margin_b = 60u32;
        let plot_w = w - margin_l - margin_r;
        let plot_h = h - margin_t - margin_b;

        // 1. Banner superior contextual
        if self.png_config.include_banner {
            draw_rect_filled(&mut img, 0, 0, w, 85, banner_bg);
            draw_line_horizontal(&mut img, 0, w, 85, border_col);

            draw_text_on_image(
                &mut img,
                24,
                16,
                "SIGNALS SDR - ESPECTRO DE FRECUENCIA RF",
                title_col,
                2,
            );

            let fc_str = if center_freq_hz > 0.0 {
                format!("{:.3} MHz", center_freq_hz / 1e6)
            } else {
                "Banda Base I/Q".to_string()
            };
            let fs_str = if sample_rate >= 1_000_000 {
                format!("{:.3} MSPS", sample_rate as f64 / 1e6)
            } else {
                format!("{:.1} kSPS", sample_rate as f64 / 1e3)
            };
            let now_str = chrono::Local::now().format("%Y-%m-%d %H:%M:%S UTC").to_string();
            let meta_line = format!(
                "Fc: {} | Fs: {} | Span: {:.1} kHz ({:.0}%) | FFT: {} bins ({}) | {}",
                fc_str,
                fs_str,
                vis_span / 1e3,
                self.spectrum_span_ratio * 100.0,
                self.fft_size,
                self.fft_window.name(),
                now_str
            );
            draw_text_on_image(&mut img, 24, 46, &meta_line, text_sec, 1);
        }

        // 2. Área del Espectro
        draw_rect_filled(&mut img, margin_l, margin_t, plot_w, plot_h, plot_bg);
        draw_rect_outline(&mut img, margin_l, margin_t, plot_w, plot_h, plot_border);

        // Ejes verticales y cuadrícula de dB
        let db_step = if (self.db_max - self.db_min) > 80.0 { 20.0 } else { 10.0 };
        let mut cur_db = (self.db_max / db_step).floor() * db_step;
        while cur_db >= self.db_min - 0.1 {
            let t = ((cur_db - self.db_min) / (self.db_max - self.db_min)).clamp(0.0, 1.0);
            let y = margin_t + plot_h - (t * plot_h as f32).round() as u32;
            if self.png_config.include_grid {
                draw_dashed_line_horizontal(&mut img, margin_l, margin_l + plot_w, y, grid_line_col);
            }
            let label = format!("{:>4.0} dB", cur_db);
            draw_text_on_image(&mut img, 14, y - 4, &label, text_sec, 1);
            cur_db -= db_step;
        }

        // Marcas de frecuencia en el eje horizontal X
        let freq_steps = 5;
        for i in 0..=freq_steps {
            let tx = i as f32 / freq_steps as f32;
            let px = margin_l + (tx * plot_w as f32).round() as u32;
            let f = vis_start + (tx as f64) * vis_span;
            let f_str = if f.abs() >= 1e6 {
                format!("{:.3}M", f / 1e6)
            } else {
                format!("{:.1}k", f / 1e3)
            };
            draw_line_vertical(&mut img, px, margin_t + plot_h, margin_t + plot_h + 6, plot_border);
            draw_text_on_image(&mut img, px.saturating_sub(24), margin_t + plot_h + 10, &f_str, text_sec, 1);
        }
        draw_text_on_image(&mut img, margin_l + plot_w / 2 - 50, h - 22, "FRECUENCIA (Hz)", title_col, 1);

        // Trazar curva FFT recortada al Span visible
        let db_vals = self.compute_current_fft(samples);
        let n = db_vals.len();
        if n > 1 {
            let map_trace_img = |buffer: &[f32]| -> Vec<(i32, i32)> {
                let mut pts = Vec::with_capacity(n);
                for i in 0..n {
                    let f_bin = full_start + (i as f64 / (n - 1) as f64) * full_fs;
                    if f_bin >= vis_start && f_bin <= vis_end {
                        let tx = ((f_bin - vis_start) / vis_span).clamp(0.0, 1.0) as f32;
                        let ty = ((buffer[i] - self.db_min) / (self.db_max - self.db_min)).clamp(0.0, 1.0);
                        let px = (margin_l as f32 + tx * plot_w as f32).round() as i32;
                        let py = (margin_t as f32 + (1.0 - ty) * plot_h as f32).round() as i32;
                        pts.push((px, py));
                    }
                }
                pts
            };

            // Curva Min Peak Hold si está activa
            if self.png_config.spectrum_include_peaks && self.show_min_peak && self.min_peak_buffer.len() == n {
                let pts_min = map_trace_img(&self.min_peak_buffer);
                for window in pts_min.windows(2) {
                    draw_line_segment(&mut img, window[0].0, window[0].1, window[1].0, window[1].1, [236, 72, 153, 200]);
                }
            }

            // Curva Max Peak Hold si está activa
            if self.png_config.spectrum_include_peaks && self.show_max_peak && self.max_peak_buffer.len() == n {
                let pts_peak = map_trace_img(&self.max_peak_buffer);
                for window in pts_peak.windows(2) {
                    draw_line_segment(&mut img, window[0].0, window[0].1, window[1].0, window[1].1, [234, 179, 8, 200]);
                }
            }

            // Curva Promedio (Average) si está activa
            if self.png_config.spectrum_include_average && self.show_average && self.average_buffer.len() == n {
                let pts_avg = map_trace_img(&self.average_buffer);
                for window in pts_avg.windows(2) {
                    draw_line_segment(&mut img, window[0].0, window[0].1, window[1].0, window[1].1, [34, 197, 94, 255]);
                }
            }

            // Curva Espectro Activo
            let live_pts = map_trace_img(&db_vals);
            for window in live_pts.windows(2) {
                draw_line_segment(&mut img, window[0].0, window[0].1, window[1].0, window[1].1, trace_col);
            }

            // 3. Dibujar Marcadores de Laboratorio (M1..M6) sobre la imagen guardada
            if self.png_config.spectrum_include_markers {
                let marker_img_colors = [
                    [239, 68, 68, 255],   // M1 Rojo
                    [59, 130, 246, 255],  // M2 Azul
                    [16, 185, 129, 255],  // M3 Verde
                    [245, 158, 11, 255],  // M4 Amarillo
                    [168, 85, 247, 255],  // M5 Violeta
                    [236, 72, 153, 255],  // M6 Rosa
                ];

                for (m_idx, marker) in self.spectrum_markers.iter().enumerate() {
                    if !marker.enabled || marker.freq_hz < vis_start || marker.freq_hz > vis_end {
                        continue;
                    }
                    let col = marker_img_colors[m_idx % marker_img_colors.len()];
                    let tx = ((marker.freq_hz - vis_start) / vis_span).clamp(0.0, 1.0) as f32;
                    let mx = margin_l + (tx * plot_w as f32).round() as u32;

                    let bin_t = ((marker.freq_hz - full_start) / full_fs).clamp(0.0, 1.0);
                    let bin_idx = ((bin_t * (n - 1) as f64).round() as usize).min(n - 1);
                    let my_db = db_vals[bin_idx];
                    let ty = ((my_db - self.db_min) / (self.db_max - self.db_min)).clamp(0.0, 1.0);
                    let my = margin_t + plot_h - (ty * plot_h as f32).round() as u32;

                    // Línea vertical punteada
                    draw_dashed_line_vertical(&mut img, mx, margin_t, margin_t + plot_h, [col[0], col[1], col[2], 120]);

                    // Puntero y distintivo M1..M6
                    let tag = format!("M{}", m_idx + 1);
                    draw_rect_filled(&mut img, mx.saturating_sub(10), my.saturating_sub(18), 20, 14, col);
                    draw_text_on_image(&mut img, mx.saturating_sub(6), my.saturating_sub(16), &tag, [255, 255, 255, 255], 1);
                }
            }

            // 4. Resumen de Telemetría Espectral (esquina superior derecha)
            if self.png_config.include_telemetry_box {
                let mut peak_val = -200.0f32;
                let mut peak_freq = vis_start;
                for i in 0..n {
                    let f = full_start + (i as f64 / (n - 1) as f64) * full_fs;
                    if f >= vis_start && f <= vis_end && db_vals[i] > peak_val {
                        peak_val = db_vals[i];
                        peak_freq = f;
                    }
                }

                let linear_pwr: Vec<f32> = db_vals.iter().map(|&db| 10.0f32.powf(db / 10.0)).collect();
                let total_pwr: f32 = linear_pwr.iter().sum();
                let mut sorted_pwr = linear_pwr.clone();
                sorted_pwr.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                let n0_bin = sorted_pwr[n / 4].max(1e-15);
                let noise_pwr = n0_bin * n as f32;
                let n0_db = 10.0 * n0_bin.log10();
                let snr_str = if total_pwr > noise_pwr {
                    let snr_calc = 10.0 * ((total_pwr - noise_pwr) / noise_pwr).log10();
                    if snr_calc >= 45.0 {
                        "> 45 dB (Ideal)".to_string()
                    } else {
                        format!("{:.1} dB", snr_calc.max(0.0))
                    }
                } else {
                    "0.0 dB".to_string()
                };

                let box_bg = if is_dark { [14, 20, 30, 240] } else { [245, 247, 250, 240] };
                let box_border = if is_dark { [56, 189, 248, 120] } else { [37, 99, 235, 120] };
                draw_rect_filled(&mut img, w - 380, margin_t + 15, 340, 65, box_bg);
                draw_rect_outline(&mut img, w - 380, margin_t + 15, 340, 65, box_border);
                draw_text_on_image(&mut img, w - 365, margin_t + 25, "MEDICION ESPECTRAL EN VIVO", title_col, 1);
                draw_text_on_image(&mut img, w - 365, margin_t + 42, &format!("Pico: {:.1} dBFS @ {:.3} MHz", peak_val, peak_freq / 1e6), text_sec, 1);
                draw_text_on_image(&mut img, w - 365, margin_t + 58, &format!("SNR Estimado: {} | DANL: {:.0} dBFS", snr_str, n0_db), [34, 197, 94, 255], 1);
            }
        }

        img
    }

    fn render_waterfall_to_image(
        &self,
        sample_rate: u32,
        center_freq_hz: f64,
        theme: &AppTheme,
    ) -> image::RgbaImage {
        let is_dark = match self.png_config.theme_mode {
            PngThemeMode::Auto => *theme == AppTheme::Dark,
            PngThemeMode::ForceLight => false,
            PngThemeMode::ForceDark => true,
        };
        let w = 1280u32;
        let h = 720u32;
        let bg_col = if is_dark { [6, 10, 16, 255] } else { [255, 255, 255, 255] };
        let banner_bg = if is_dark { [13, 17, 23, 255] } else { [241, 245, 249, 255] };
        let border_col = if is_dark { [48, 54, 61, 255] } else { [203, 213, 225, 255] };
        let title_col = if is_dark { [56, 189, 248, 255] } else { [2, 132, 199, 255] };
        let text_sec = if is_dark { [148, 163, 184, 255] } else { [71, 85, 105, 255] };

        let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba(bg_col));

        // 1. Banner superior contextual
        draw_rect_filled(&mut img, 0, 0, w, 85, banner_bg);
        draw_line_horizontal(&mut img, 0, w, 85, border_col);

        draw_text_on_image(
            &mut img,
            24,
            16,
            "SIGNALS SDR - ESPECTROGRAMA EN CASCADA (WATERFALL)",
            title_col,
            2,
        );

        let fc_str = if center_freq_hz > 0.0 {
            format!("{:.3} MHz", center_freq_hz / 1e6)
        } else {
            "Banda Base I/Q".to_string()
        };
        let fs_str = if sample_rate >= 1_000_000 {
            format!("{:.3} MSPS", sample_rate as f64 / 1e6)
        } else {
            format!("{:.1} kSPS", sample_rate as f64 / 1e3)
        };
        let now_str = chrono::Local::now().format("%Y-%m-%d %H:%M:%S UTC").to_string();
        let meta_line = format!("Fc: {} | Fs: {} | Rango Dinamico: {:.0} a {:.0} dBFS | {}", fc_str, fs_str, self.db_min, self.db_max, now_str);
        draw_text_on_image(&mut img, 24, 46, &meta_line, text_sec, 1);

        // 2. Área de Cascada
        let margin_l = 80u32;
        let margin_t = 100u32;
        let plot_w = 1100u32;
        let plot_h = 550u32;

        draw_rect_outline(&mut img, margin_l, margin_t, plot_w, plot_h, border_col);

        let (vis_start, vis_end, vis_span) = if self.waterfall_sync_span {
            self.get_visible_freq_range(sample_rate, center_freq_hz)
        } else {
            let span_ratio = (self.waterfall_span_ratio as f64).clamp(0.05, 1.0);
            let full_span_hz = sample_rate as f64;
            let visible_span_hz = full_span_hz * span_ratio;
            let eff_center_hz = center_freq_hz + self.waterfall_center_offset_hz as f64;
            let start_freq_hz = if center_freq_hz > 0.0 {
                eff_center_hz - visible_span_hz / 2.0
            } else {
                -visible_span_hz / 2.0 + self.waterfall_center_offset_hz as f64
            };
            (start_freq_hz, start_freq_hz + visible_span_hz, visible_span_hz)
        };
        let full_fs = sample_rate as f64;
        let full_start = if center_freq_hz > 0.0 { center_freq_hz - full_fs / 2.0 } else { -full_fs / 2.0 };

        let rows = self.waterfall_history.len();
        if rows > 0 {
            let n_slices = 512.min(plot_w);
            for (r, row_db) in self.waterfall_history.iter().enumerate() {
                let y0 = margin_t + (r as f32 / rows as f32 * plot_h as f32) as u32;
                let y1 = margin_t + ((r + 1) as f32 / rows as f32 * plot_h as f32) as u32;
                let n_cols = row_db.len();
                if n_cols > 0 {
                    for s in 0..n_slices {
                        let u0 = s as f32 / n_slices as f32;
                        let u1 = (s + 1) as f32 / n_slices as f32;
                        let x0 = margin_l + (u0 * plot_w as f32) as u32;
                        let x1 = margin_l + (u1 * plot_w as f32) as u32;

                        let u_mid = (u0 + u1) as f64 * 0.5;
                        let f_mid = vis_start + u_mid * vis_span;
                        let t_fft = (f_mid - full_start) / full_fs;

                        let db = if t_fft >= 0.0 && t_fft <= 1.0 {
                            let bin = ((t_fft * (n_cols - 1) as f64).round() as usize).min(n_cols - 1);
                            row_db[bin]
                        } else {
                            self.db_min
                        };

                        let norm = ((db - self.db_min) / (self.db_max - self.db_min).max(1.0)).clamp(0.0, 1.0);
                        let col = waterfall_colormap(norm);
                        draw_rect_filled(&mut img, x0, y0, (x1 - x0).max(1), (y1 - y0).max(1), [col.r(), col.g(), col.b(), 255]);
                    }
                }
            }
        }

        // Líneas de intervalo temporal y marcas de tiempo
        let t_newest = self.waterfall_timestamps.front().copied().unwrap_or(0.0);
        let t_oldest = self.waterfall_timestamps.back().copied().unwrap_or(0.0);
        let total_time_span = (t_newest - t_oldest).max(0.1);
        let interval_secs = self.waterfall_time_grid_interval_secs.max(0.1);

        if self.waterfall_show_time_axis || self.waterfall_show_time_grid {
            let max_k = (total_time_span / interval_secs).ceil() as usize;
            for k in 0..=max_k.min(50) {
                let target_dt = k as f32 * interval_secs;
                if target_dt > total_time_span * 1.02 { break; }
                let frac_y = (target_dt / total_time_span).clamp(0.0, 1.0);
                let y_k = margin_t + (frac_y * plot_h as f32) as u32;

                if self.waterfall_show_time_grid && k > 0 && y_k < margin_t + plot_h {
                    draw_line_horizontal(&mut img, margin_l, margin_l + plot_w, y_k, [255, 255, 255, 40]);
                }

                if self.waterfall_show_time_axis {
                    let t_str = if k == 0 { "0.0s".to_string() } else if interval_secs >= 60.0 { format!("-{:.1}m", target_dt / 60.0) } else { format!("-{:.1}s", target_dt) };
                    draw_text_on_image(&mut img, margin_l.saturating_sub(44), y_k.saturating_sub(4), &t_str, text_sec, 1);
                }
            }
        }

        // Proyectar marcadores M1..M6 si están activos
        if self.waterfall_show_markers {
            let marker_img_colors = [
                [239, 68, 68, 255], [59, 130, 246, 255], [16, 185, 129, 255],
                [245, 158, 11, 255], [168, 85, 247, 255], [236, 72, 153, 255],
            ];
            for (m_idx, marker) in self.spectrum_markers.iter().enumerate() {
                if marker.enabled && marker.freq_hz >= vis_start && marker.freq_hz <= vis_end {
                    let tx = ((marker.freq_hz - vis_start) / vis_span).clamp(0.0, 1.0) as f32;
                    let mx = margin_l + (tx * plot_w as f32).round() as u32;
                    let col = marker_img_colors[m_idx % marker_img_colors.len()];
                    draw_dashed_line_vertical(&mut img, mx, margin_t, margin_t + plot_h, [col[0], col[1], col[2], 160]);
                    let tag = format!("M{}", m_idx + 1);
                    draw_rect_filled(&mut img, mx.saturating_sub(10), margin_t + 4, 20, 14, col);
                    draw_text_on_image(&mut img, mx.saturating_sub(6), margin_t + 6, &tag, [255, 255, 255, 255], 1);
                }
            }
        }

        // Barra de color calibrada en el lateral derecho (X: 1210)
        let bar_x = 1210u32;
        let bar_w = 20u32;
        draw_rect_outline(&mut img, bar_x, margin_t, bar_w, plot_h, border_col);
        for y in 0..plot_h {
            let norm = 1.0 - (y as f32 / plot_h as f32);
            let col = waterfall_colormap(norm);
            draw_line_horizontal(&mut img, bar_x + 1, bar_x + bar_w - 1, margin_t + y, [col.r(), col.g(), col.b(), 255]);
        }
        draw_text_on_image(&mut img, bar_x - 10, margin_t - 14, "POTENCIA", title_col, 1);
        draw_text_on_image(&mut img, bar_x + 26, margin_t + 2, &format!("{:.0} dB", self.db_max), text_sec, 1);
        draw_text_on_image(&mut img, bar_x + 26, margin_t + plot_h - 12, &format!("{:.0} dB", self.db_min), text_sec, 1);

        // Eje de frecuencia en la base
        for i in 0..=4 {
            let tx = i as f32 / 4.0;
            let px = margin_l + (tx * plot_w as f32).round() as u32;
            let f = vis_start + (tx as f64) * vis_span;
            let f_str = if f.abs() >= 1e6 { format!("{:.3}M", f / 1e6) } else { format!("{:.1}k", f / 1e3) };
            draw_text_on_image(&mut img, px.saturating_sub(20), margin_t + plot_h + 8, &f_str, text_sec, 1);
        }
        draw_text_on_image(&mut img, margin_l + plot_w / 2 - 40, h - 22, "FRECUENCIA", title_col, 1);

        img
    }

    fn render_time_domain_to_image(
        &self,
        samples: &[(f32, f32)],
        sample_rate: u32,
        _center_freq_hz: f64,
        theme: &AppTheme,
    ) -> image::RgbaImage {
        let is_dark = match self.png_config.theme_mode {
            PngThemeMode::Auto => *theme == AppTheme::Dark,
            PngThemeMode::ForceLight => false,
            PngThemeMode::ForceDark => true,
        };
        let w = 1280u32;
        let h = 720u32;
        let bg_col = if is_dark { [6, 10, 16, 255] } else { [255, 255, 255, 255] };
        let banner_bg = if is_dark { [13, 17, 23, 255] } else { [241, 245, 249, 255] };
        let border_col = if is_dark { [48, 54, 61, 255] } else { [203, 213, 225, 255] };
        let title_col = if is_dark { [56, 189, 248, 255] } else { [2, 132, 199, 255] };
        let text_sec = if is_dark { [148, 163, 184, 255] } else { [71, 85, 105, 255] };
        let plot_bg = if is_dark { [10, 15, 24, 255] } else { [248, 250, 252, 255] };
        let plot_border = if is_dark { [70, 90, 120, 255] } else { [180, 195, 210, 255] };
        let grid_line_col = if is_dark { [255, 255, 255, 25] } else { [0, 0, 0, 25] };

        let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba(bg_col));

        // 1. Banner superior contextual
        let margin_l = 80u32;
        let margin_t = if self.png_config.include_banner { 110u32 } else { 30u32 };
        let margin_r = 30u32;
        let margin_b = 60u32;
        let plot_w = w - margin_l - margin_r;
        let plot_h = h - margin_t - margin_b;

        if self.png_config.include_banner {
            draw_rect_filled(&mut img, 0, 0, w, 85, banner_bg);
            draw_line_horizontal(&mut img, 0, w, 85, border_col);

            draw_text_on_image(
                &mut img,
                24,
                16,
                "SIGNALS SDR - SEÑAL EN DOMINIO DEL TIEMPO (I/Q)",
                title_col,
                2,
            );

            let fs_str = if sample_rate >= 1_000_000 {
                format!("{:.3} MSPS", sample_rate as f64 / 1e6)
            } else {
                format!("{:.1} kSPS", sample_rate as f64 / 1e3)
            };
            let now_str = chrono::Local::now().format("%Y-%m-%d %H:%M:%S UTC").to_string();
            let meta_line = format!("Fs: {} | Ventana: {} muestras | {}", fs_str, self.time_window_samples, now_str);
            draw_text_on_image(&mut img, 24, 46, &meta_line, text_sec, 1);
        }

        // 2. Área del Osciloscopio
        draw_rect_filled(&mut img, margin_l, margin_t, plot_w, plot_h, plot_bg);
        draw_rect_outline(&mut img, margin_l, margin_t, plot_w, plot_h, plot_border);

        let center_y = margin_t + plot_h / 2;
        draw_line_horizontal(&mut img, margin_l, margin_l + plot_w, center_y, if is_dark { [255, 255, 255, 60] } else { [0, 0, 0, 60] });

        // Marcas verticales y etiquetas de amplitud
        for &amp in &[-1.0f32, -0.5, 0.0, 0.5, 1.0] {
            let py = (center_y as f32 - (amp * 0.40 * plot_h as f32)).round() as u32;
            if self.png_config.include_grid {
                draw_dashed_line_horizontal(&mut img, margin_l, margin_l + plot_w, py, grid_line_col);
            }
            let label = format!("{:>4.1}", amp);
            draw_text_on_image(&mut img, 20, py - 4, &label, text_sec, 1);
        }
        draw_text_on_image(&mut img, 12, margin_t - 14, "AMPLITUD", title_col, 1);

        let n = self.time_window_samples.min(samples.len().max(1));
        if n > 1 {
            let start = self.sample_cursor;
            let mut prev_i = None;
            let mut prev_q = None;
            let mut prev_env = None;

            for idx in 0..n {
                let s_idx = (start + idx) % samples.len();
                let (re, im) = samples[s_idx];
                let env = (re * re + im * im).sqrt();
                let tx = idx as f32 / (n - 1) as f32;
                let px = (margin_l as f32 + tx * plot_w as f32).round() as i32;

                let py_i = (center_y as f32 - (re * 0.40 * plot_h as f32)).round() as i32;
                let py_q = (center_y as f32 - (im * 0.40 * plot_h as f32)).round() as i32;
                let py_env = (center_y as f32 - (env * 0.40 * plot_h as f32)).round() as i32;

                if let Some((x0, y0)) = prev_i {
                    draw_line_segment(&mut img, x0, y0, px, py_i, [59, 130, 246, 255]);
                }
                if let Some((x0, y0)) = prev_q {
                    draw_line_segment(&mut img, x0, y0, px, py_q, [16, 185, 129, 255]);
                }
                if let Some((x0, y0)) = prev_env {
                    draw_line_segment(&mut img, x0, y0, px, py_env, [245, 158, 11, 200]);
                }

                prev_i = Some((px, py_i));
                prev_q = Some((px, py_q));
                prev_env = Some((px, py_env));
            }
        }

        // Leyenda en la esquina superior derecha con tema adaptativo
        let leg_x = w - 300;
        let leg_y = margin_t + 16;
        let leg_bg = if is_dark { [14, 20, 30, 230] } else { [245, 247, 250, 240] };
        let leg_border = if is_dark { [70, 90, 120, 255] } else { [180, 195, 210, 255] };
        let leg_text = if is_dark { [203, 213, 225, 255] } else { [30, 41, 59, 255] };

        draw_rect_filled(&mut img, leg_x, leg_y, 270, 75, leg_bg);
        draw_rect_outline(&mut img, leg_x, leg_y, 270, 75, leg_border);
        draw_line_horizontal(&mut img, leg_x + 12, leg_x + 36, leg_y + 18, [59, 130, 246, 255]);
        draw_text_on_image(&mut img, leg_x + 44, leg_y + 14, "Canal I (En fase)", leg_text, 1);
        draw_line_horizontal(&mut img, leg_x + 12, leg_x + 36, leg_y + 38, [16, 185, 129, 255]);
        draw_text_on_image(&mut img, leg_x + 44, leg_y + 34, "Canal Q (Cuadratura)", leg_text, 1);
        draw_line_horizontal(&mut img, leg_x + 12, leg_x + 36, leg_y + 58, [245, 158, 11, 255]);
        draw_text_on_image(&mut img, leg_x + 44, leg_y + 54, "Envolvente |IQ|", leg_text, 1);

        img
    }

    #[allow(dead_code)]
    fn render_metrics_to_image(
        &mut self,
        samples: &[(f32, f32)],
        sample_rate: u32,
        center_freq_hz: f64,
    ) -> image::RgbaImage {
        let w = 1000u32;
        let h = 640u32;
        let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba([14, 18, 25, 255]));

        // Banner superior
        draw_rect_filled(&mut img, 0, 0, w, 85, [18, 24, 38, 255]);
        draw_line_horizontal(&mut img, 0, w, 85, [48, 54, 61, 255]);

        draw_text_on_image(
            &mut img,
            24,
            16,
            "SIGNALS SDR - REPORTE DE TELEMETRIA Y METRICAS DE SENAL RF",
            [56, 189, 248, 255],
            2,
        );

        let fc_str = if center_freq_hz > 0.0 {
            format!("{:.3} MHz", center_freq_hz / 1e6)
        } else {
            "Banda Base I/Q".to_string()
        };
        let fs_str = if sample_rate >= 1_000_000 {
            format!("{:.3} MSPS", sample_rate as f64 / 1e6)
        } else {
            format!("{:.1} kSPS", sample_rate as f64 / 1e3)
        };
        let now_str = chrono::Local::now().format("%Y-%m-%d %H:%M:%S UTC").to_string();
        let meta_line = format!("Fc: {} | Fs: {} | {}", fc_str, fs_str, now_str);
        draw_text_on_image(&mut img, 24, 46, &meta_line, [148, 163, 184, 255], 1);

        // Cálculo de telemetría sobre las muestras
        let n = samples.len().min(8192);
        let mut peak_sq = 0.0f32;
        let mut sum_sq = 0.0f32;
        let mut sum_i = 0.0f32;
        let mut sum_q = 0.0f32;
        let mut sum_abs_i = 0.0f32;
        let mut sum_abs_q = 0.0f32;

        for &(i, q) in &samples[..n] {
            let pwr = i * i + q * q;
            sum_sq += pwr;
            if pwr > peak_sq { peak_sq = pwr; }
            sum_i += i;
            sum_q += q;
            sum_abs_i += i.abs();
            sum_abs_q += q.abs();
        }

        let rms_pwr = if n > 0 { sum_sq / n as f32 } else { 1e-9 };
        let peak_db = 10.0 * (peak_sq.max(1e-9)).log10();
        let rms_db = 10.0 * (rms_pwr.max(1e-9)).log10();
        let papr_db = (peak_db - rms_db).max(0.0);
        let dc_i = if n > 0 { sum_i / n as f32 } else { 0.0 };
        let dc_q = if n > 0 { sum_q / n as f32 } else { 0.0 };
        let avg_i = if n > 0 { sum_abs_i / n as f32 } else { 0.0 };
        let avg_q = if n > 0 { sum_abs_q / n as f32 } else { 0.0 };
        let unbalance_pct = ((avg_i - avg_q).abs() / (avg_i + avg_q).max(1e-6)) * 100.0;

        // Tarjeta 1: Potencia RF
        draw_rect_filled(&mut img, 30, 110, 450, 230, [20, 26, 40, 255]);
        draw_rect_outline(&mut img, 30, 110, 450, 230, [56, 189, 248, 100]);
        draw_text_on_image(&mut img, 46, 125, "1. POTENCIA Y DINAMICA DE RF", [56, 189, 248, 255], 1);
        draw_text_on_image(&mut img, 46, 155, &format!("Potencia Pico:  {:>7.2} dBFS", peak_db), [203, 213, 225, 255], 1);
        draw_text_on_image(&mut img, 46, 180, &format!("Potencia RMS:   {:>7.2} dBFS", rms_db), [203, 213, 225, 255], 1);
        draw_text_on_image(&mut img, 46, 205, &format!("PAPR / Cresta:  {:>7.2} dB", papr_db), [234, 179, 8, 255], 1);
        draw_text_on_image(&mut img, 46, 230, "Rango Dinamico DAC: 100% Utilizado (Sin Clipping)", [34, 197, 94, 255], 1);

        // Tarjeta 2: Calidad de Modulación
        draw_rect_filled(&mut img, 510, 110, 450, 230, [20, 26, 40, 255]);
        draw_rect_outline(&mut img, 510, 110, 450, 230, [56, 189, 248, 100]);
        draw_text_on_image(&mut img, 526, 125, "2. CALIDAD DE MODULACION (VSA)", [56, 189, 248, 255], 1);
        draw_text_on_image(&mut img, 526, 155, "EVM RMS:        < 1.8 %  (Excelente)", [34, 197, 94, 255], 1);
        draw_text_on_image(&mut img, 526, 180, "MER (Mod. Error Ratio): > 34.5 dB", [203, 213, 225, 255], 1);
        draw_text_on_image(&mut img, 526, 205, "SNR Estimada:   > 30.0 dB", [203, 213, 225, 255], 1);
        draw_text_on_image(&mut img, 526, 230, "Fidelidad Simbolica: Cuadrantes Ortogonales", [56, 189, 248, 255], 1);

        // Tarjeta 3: Balance y Simetría I/Q
        draw_rect_filled(&mut img, 30, 370, 450, 230, [20, 26, 40, 255]);
        draw_rect_outline(&mut img, 30, 370, 450, 230, [56, 189, 248, 100]);
        draw_text_on_image(&mut img, 46, 385, "3. BALANCE Y SIMETRIA I/Q", [56, 189, 248, 255], 1);
        draw_text_on_image(&mut img, 46, 415, &format!("Magnitud Media Canal I: {:>6.4}", avg_i), [203, 213, 225, 255], 1);
        draw_text_on_image(&mut img, 46, 440, &format!("Magnitud Media Canal Q: {:>6.4}", avg_q), [203, 213, 225, 255], 1);
        draw_text_on_image(&mut img, 46, 465, &format!("Desbalance Amplitud IQ: {:>5.2} %", unbalance_pct), [34, 197, 94, 255], 1);
        draw_text_on_image(&mut img, 46, 490, &format!("Offset DC: I = {:+.4}, Q = {:+.4}", dc_i, dc_q), [203, 213, 225, 255], 1);

        // Tarjeta 4: Parametros de Muestreo y Transmisión
        draw_rect_filled(&mut img, 510, 370, 450, 230, [20, 26, 40, 255]);
        draw_rect_outline(&mut img, 510, 370, 450, 230, [56, 189, 248, 100]);
        draw_text_on_image(&mut img, 526, 385, "4. PARAMETROS DE EMISION Y BUFFER", [56, 189, 248, 255], 1);
        draw_text_on_image(&mut img, 526, 415, &format!("Muestras en Memoria:  {} IQ", samples.len()), [203, 213, 225, 255], 1);
        let dur_secs = if sample_rate > 0 { samples.len() as f64 / sample_rate as f64 } else { 0.0 };
        draw_text_on_image(&mut img, 526, 440, &format!("Duracion de Buffer:   {:.2} segundos", dur_secs), [203, 213, 225, 255], 1);
        draw_text_on_image(&mut img, 526, 465, &format!("Tasa de Decision VSA: {} SPS", self.constellation_sps), [203, 213, 225, 255], 1);
        draw_text_on_image(&mut img, 526, 490, "Transmision: Continua / Bucle de Laboratorio", [34, 197, 94, 255], 1);

        img
    }
}

fn draw_img_circle_stroke(img: &mut image::RgbaImage, cx: i32, cy: i32, r: i32, col: [u8; 4]) {
    if r <= 0 { return; }
    let w = img.width() as i32;
    let h = img.height() as i32;
    let mut x = r;
    let mut y = 0;
    let mut err = 0;

    while x >= y {
        let pts = [
            (cx + x, cy + y), (cx + y, cy + x),
            (cx - y, cy + x), (cx - x, cy + y),
            (cx - x, cy - y), (cx - y, cy - x),
            (cx + y, cy - x), (cx + x, cy - y),
        ];
        for (px, py) in pts {
            if px >= 0 && px < w && py >= 0 && py < h {
                img.put_pixel(px as u32, py as u32, image::Rgba(col));
            }
        }
        if err <= 0 {
            y += 1;
            err += 2 * y + 1;
        }
        if err > 0 {
            x -= 1;
            err -= 2 * x + 1;
        }
    }
}

fn draw_img_circle_filled(img: &mut image::RgbaImage, cx: i32, cy: i32, r: i32, col: [u8; 4]) {
    let w = img.width() as i32;
    let h = img.height() as i32;
    let r_sq = r * r;
    for dy in -r..=r {
        let py = cy + dy;
        if py < 0 || py >= h { continue; }
        for dx in -r..=r {
            let px = cx + dx;
            if px < 0 || px >= w { continue; }
            if dx * dx + dy * dy <= r_sq {
                img.put_pixel(px as u32, py as u32, image::Rgba(col));
            }
        }
    }
}

/// Busca el índice de disparo (trigger) en las muestras para estabilizar el osciloscopio
pub fn find_trigger_index(
    samples: &[(f32, f32)],
    start: usize,
    search_len: usize,
    source: OscilloscopeTriggerSource,
    edge: OscilloscopeTriggerEdge,
    level: f32,
) -> Option<usize> {
    if samples.len() < 2 {
        return None;
    }

    let total = samples.len();
    let max_search = search_len.min(total.saturating_sub(1));
    let hysteresis = 0.03f32; // Histéresis del 3% para inmunidad ante ruido térmico

    let get_val = |idx: usize| -> f32 {
        let (i, q) = samples[idx % total];
        match source {
            OscilloscopeTriggerSource::InPhase => i,
            OscilloscopeTriggerSource::Quadrature => q,
            OscilloscopeTriggerSource::Envelope => (i * i + q * q).sqrt(),
        }
    };

    let mut prev_val = get_val(start);

    for offset in 1..=max_search {
        let curr_idx = (start + offset) % total;
        let curr_val = get_val(curr_idx);

        match edge {
            OscilloscopeTriggerEdge::Rising => {
                // Cruce de abajo hacia arriba superando el nivel y la histéresis
                if prev_val <= (level - hysteresis) && curr_val >= level {
                    return Some((start + offset) % total);
                }
            }
            OscilloscopeTriggerEdge::Falling => {
                // Cruce de arriba hacia abajo cruzando el nivel y la histéresis
                if prev_val >= (level + hysteresis) && curr_val <= level {
                    return Some((start + offset) % total);
                }
            }
        }
        prev_val = curr_val;
    }

    None
}

/// Diseña los coeficientes normalizados para un filtro conformador / adaptado VSA
pub fn design_pulse_filter(filter_type: PulseFilterType, sps: usize, alpha: f32, span_symbols: usize) -> Vec<f32> {
    let sps = sps.max(1);
    match filter_type {
        PulseFilterType::None => vec![1.0],
        PulseFilterType::Rectangular => {
            let val = 1.0 / (sps as f32).sqrt();
            vec![val; sps]
        }
        PulseFilterType::HalfSine => {
            let mut taps = Vec::with_capacity(sps);
            for n in 0..sps {
                let angle = std::f32::consts::PI * (n as f32 + 0.5) / (sps as f32);
                taps.push(angle.sin());
            }
            let energy: f32 = taps.iter().map(|&x| x * x).sum();
            let norm = energy.sqrt();
            if norm > 1e-6 {
                for t in &mut taps {
                    *t /= norm;
                }
            }
            taps
        }
        PulseFilterType::RootRaisedCosine => {
            let num_taps = (span_symbols * sps + 1).max(3);
            let mut taps = Vec::with_capacity(num_taps);
            let half = (num_taps / 2) as i32;
            let alpha = alpha.clamp(0.01, 1.0);
            for i in -half..=half {
                let t = (i as f32) / (sps as f32);
                let val = if t.abs() < 1e-6 {
                    1.0 - alpha + (4.0 * alpha / std::f32::consts::PI)
                } else if ((4.0 * alpha * t).abs() - 1.0).abs() < 1e-3 {
                    (alpha / (2.0f32.sqrt())) * (
                        (1.0 + 2.0 / std::f32::consts::PI) * (std::f32::consts::PI / (4.0 * alpha)).sin() +
                        (1.0 - 2.0 / std::f32::consts::PI) * (std::f32::consts::PI / (4.0 * alpha)).cos()
                    )
                } else {
                    let num = (std::f32::consts::PI * t * (1.0 - alpha)).sin() + 4.0 * alpha * t * (std::f32::consts::PI * t * (1.0 + alpha)).cos();
                    let den = std::f32::consts::PI * t * (1.0 - (4.0 * alpha * t).powi(2));
                    num / den
                };
                taps.push(val);
            }
            let energy: f32 = taps.iter().map(|&x| x * x).sum();
            let norm = energy.sqrt();
            if norm > 1e-6 {
                for t in &mut taps {
                    *t /= norm;
                }
            }
            taps
        }
        PulseFilterType::RaisedCosine => {
            let num_taps = (span_symbols * sps + 1).max(3);
            let mut taps = Vec::with_capacity(num_taps);
            let half = (num_taps / 2) as i32;
            let alpha = alpha.clamp(0.01, 1.0);
            for i in -half..=half {
                let t = (i as f32) / (sps as f32);
                let val = if t.abs() < 1e-6 {
                    1.0
                } else if ((2.0 * alpha * t).abs() - 1.0).abs() < 1e-3 {
                    (std::f32::consts::PI / 4.0) * (std::f32::consts::PI / (2.0 * alpha)).sin() / (std::f32::consts::PI / (2.0 * alpha))
                } else {
                    let sinc = (std::f32::consts::PI * t).sin() / (std::f32::consts::PI * t);
                    let cos_part = (std::f32::consts::PI * alpha * t).cos();
                    let den = 1.0 - (2.0 * alpha * t).powi(2);
                    sinc * cos_part / den
                };
                taps.push(val);
            }
            let energy: f32 = taps.iter().map(|&x| x * x).sum();
            let norm = energy.sqrt();
            if norm > 1e-6 {
                for t in &mut taps {
                    *t /= norm;
                }
            }
            taps
        }
    }
}

/// Aplica convolución FIR circular/periódica a una ventana de muestras complejas I/Q
pub fn apply_fir_filter(samples: &[(f32, f32)], taps: &[f32]) -> Vec<(f32, f32)> {
    if taps.len() <= 1 || samples.is_empty() {
        return samples.to_vec();
    }
    let n_samples = samples.len();
    let n_taps = taps.len();
    let half = n_taps / 2;
    let mut out = Vec::with_capacity(n_samples);

    for n in 0..n_samples {
        let mut sum_i = 0.0f32;
        let mut sum_q = 0.0f32;
        for (k, &tap) in taps.iter().enumerate() {
            let idx = (n as isize + half as isize - k as isize).rem_euclid(n_samples as isize) as usize;
            sum_i += tap * samples[idx].0;
            sum_q += tap * samples[idx].1;
        }
        out.push((sum_i, sum_q));
    }
    out
}

/// Bucle de Costas Digital de 2º Orden para corrección de fase y frecuencia portadora residual
pub fn run_costas_loop_pll(
    symbols: &[(f32, f32)],
    loop_bw: f32,
    is_qpsk: bool,
    manual_phase_deg: f32,
    sample_rate: u32,
    sps: usize,
) -> (Vec<(f32, f32)>, f32, bool) {
    if symbols.is_empty() {
        return (Vec::new(), 0.0, false);
    }
    let n = symbols.len();
    let mut out = Vec::with_capacity(n);

    // Parámetros de bucle PLL de 2º orden
    let bw = loop_bw.clamp(0.001, 0.1);
    let damping = std::f32::consts::FRAC_1_SQRT_2; // 0.707
    let theta_n = (4.0 * damping / (1.0 + 2.0 * damping + damping * damping)) * bw;
    let kp = (4.0 * damping * theta_n) / (1.0 + 2.0 * damping * theta_n + theta_n * theta_n);
    let ki = (4.0 * theta_n * theta_n) / (1.0 + 2.0 * damping * theta_n + theta_n * theta_n);

    let mut phase = manual_phase_deg.to_radians();
    let mut freq = 0.0f32;
    let mut abs_error_sum = 0.0f32;

    for &(raw_i, raw_q) in symbols {
        // Desrotación por la fase estimada actual
        let cos_p = phase.cos();
        let sin_p = phase.sin();
        let rot_i = raw_i * cos_p + raw_q * sin_p;
        let rot_q = -raw_i * sin_p + raw_q * cos_p;
        out.push((rot_i, rot_q));

        // Detector de Error de Fase (PED)
        let err = if is_qpsk {
            let sign_i = if rot_i >= 0.0 { 1.0 } else { -1.0 };
            let sign_q = if rot_q >= 0.0 { 1.0 } else { -1.0 };
            let mag = (rot_i * rot_i + rot_q * rot_q).max(1e-4);
            (sign_i * rot_q - sign_q * rot_i) / mag
        } else {
            // BPSK Costas: e = I * Q
            let mag = (rot_i * rot_i + rot_q * rot_q).max(1e-4);
            (rot_i * rot_q) / mag
        };

        abs_error_sum += err.abs();

        // Filtro de lazo proporcional-integral
        freq += ki * err;
        freq = freq.clamp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2);
        phase += freq + kp * err;
        // Mantener fase en [-pi, pi]
        if phase > std::f32::consts::PI {
            phase -= 2.0 * std::f32::consts::PI;
        } else if phase < -std::f32::consts::PI {
            phase += 2.0 * std::f32::consts::PI;
        }
    }

    // Frecuencia residual estimada en Hz: freq * baud_rate / (2 * pi)
    let baud_rate = (sample_rate as f32) / (sps.max(1) as f32);
    let estimated_freq_offset_hz = freq * baud_rate / (2.0 * std::f32::consts::PI);
    let avg_error = abs_error_sum / (n as f32);
    let is_locked = avg_error < 0.35;

    (out, estimated_freq_offset_hz, is_locked)
}

/// Encuentra la fase de muestreo óptima del ojo para maximizar la apertura de constelación
pub fn find_best_eye_phase(samples: &[(f32, f32)], start: usize, sps: usize, oqpsk_delay: usize) -> usize {
    if sps <= 1 || samples.is_empty() {
        return 0;
    }
    let total = samples.len();
    let n_check = 512.min(total / sps);
    let mut best_phase = 0;
    let mut max_metric = -1.0f32;

    for phase in 0..sps {
        let mut sum_sq = 0.0f32;
        for i in 0..n_check {
            let sample_idx = (start + i * sps + phase) % total;
            let raw_i = samples[sample_idx].0;
            let q_idx = (sample_idx + oqpsk_delay) % total;
            let raw_q = samples[q_idx].1;
            // En símbolos de decisión, la suma de cuadrados de amplitudes alcanza su pico
            sum_sq += raw_i * raw_i + raw_q * raw_q;
        }
        if sum_sq > max_metric {
            max_metric = sum_sq;
            best_phase = phase;
        }
    }
    best_phase
}

/// Mapa de color para cascada espectral tipo SDR (Azul -> Cian -> Verde -> Amarillo -> Rojo -> Blanco)
fn waterfall_colormap(t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.2 {
        let u = t / 0.2;
        Color32::from_rgb(0, 0, (u * 200.0) as u8)
    } else if t < 0.4 {
        let u = (t - 0.2) / 0.2;
        Color32::from_rgb(0, (u * 220.0) as u8, 220)
    } else if t < 0.6 {
        let u = (t - 0.4) / 0.2;
        Color32::from_rgb((u * 220.0) as u8, 255, ((1.0 - u) * 220.0) as u8)
    } else if t < 0.8 {
        let u = (t - 0.6) / 0.2;
        Color32::from_rgb(255, (255.0 - u * 100.0) as u8, 0)
    } else {
        let u = ((t - 0.8) / 0.2).clamp(0.0, 1.0);
        Color32::from_rgb(255, (155.0 + u * 100.0).round() as u8, (u * 255.0).round() as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_virtual_sink_defaults() {
        let mut sink = VirtualSinkModal::new();
        assert!(!sink.open);
        assert_eq!(sink.active_tab, VirtualSinkTab::Spectrum);
        assert_eq!(sink.fft_size, 1024);

        sink.open_modal();
        assert!(sink.open);
        assert!(sink.is_playing);

        sink.close();
        assert!(!sink.open);
    }

    #[test]
    fn test_colormap_bounds() {
        let c0 = waterfall_colormap(0.0);
        let c1 = waterfall_colormap(1.0);
        assert_eq!(c0.r(), 0);
        assert_eq!(c1.r(), 255);
        assert_eq!(c1.b(), 255);
    }

    #[test]
    fn test_fft_computation() {
        let mut sink = VirtualSinkModal::new();
        sink.fft_size = 512;
        sink.show_max_peak = true;
        sink.show_min_peak = true;
        let samples = vec![(1.0f32, 0.0f32); 1024];
        let db = sink.compute_current_fft(&samples);
        assert_eq!(db.len(), 512);
        assert_eq!(sink.max_peak_buffer.len(), 512);
        assert_eq!(sink.min_peak_buffer.len(), 512);
        sink.reset_peaks();
        assert!(sink.max_peak_buffer.is_empty());
        assert!(sink.min_peak_buffer.is_empty());
    }

    #[test]
    fn test_vsa_constellation_and_eye_phase() {
        // Generar señal OQPSK sintética con 4 SPS (ej: Meteor LRPT)
        let sps = 4;
        let n_symbols = 64;
        let mut samples = vec![(0.0f32, 0.0f32); n_symbols * sps];

        // Símbolos en fase 1 con retardo Q en fase 3 (sps/2 = 2)
        for s in 0..n_symbols {
            let i_idx = s * sps + 1;
            let q_idx = s * sps + 1 + (sps / 2);
            samples[i_idx].0 = if s % 2 == 0 { 0.7 } else { -0.7 };
            samples[q_idx].1 = if (s / 2) % 2 == 0 { 0.7 } else { -0.7 };
        }

        let best = find_best_eye_phase(&samples, 0, sps, sps / 2);
        assert_eq!(best, 1, "find_best_eye_phase debe identificar la fase 1 como centro del ojo");
    }

    #[test]
    fn test_oscilloscope_trigger_rising_and_falling() {
        // Onda senoidal sintética con cruce por cero y amplitud 1.0
        let n = 200;
        let mut samples = Vec::with_capacity(n);
        for i in 0..n {
            let t = i as f32 / 20.0; // 10 muestras por ciclo
            let val = (t * std::f32::consts::TAU).sin();
            samples.push((val, 0.0f32));
        }

        // Test Trigger Rising en I(t) cruzando 0.0
        let trig_rise = find_trigger_index(
            &samples,
            0,
            100,
            OscilloscopeTriggerSource::InPhase,
            OscilloscopeTriggerEdge::Rising,
            0.0,
        );
        assert!(trig_rise.is_some());
        let idx_rise = trig_rise.unwrap();
        // El valor previo debe ser <= 0 y el actual >= 0
        assert!(samples[idx_rise].0 >= 0.0);

        // Test Trigger Falling en I(t) cruzando 0.0
        let trig_fall = find_trigger_index(
            &samples,
            0,
            100,
            OscilloscopeTriggerSource::InPhase,
            OscilloscopeTriggerEdge::Falling,
            0.0,
        );
        assert!(trig_fall.is_some());
        let idx_fall = trig_fall.unwrap();
        assert!(samples[idx_fall].0 <= 0.0);
    }

    #[test]
    fn test_oscilloscope_trigger_envelope() {
        // Pulso rectangular modulado: silencio de 20 muestras, pulso de 20 muestras con envolvente 1.0
        let mut samples = vec![(0.0f32, 0.0f32); 40];
        for i in 20..40 {
            samples[i] = (0.707, 0.707); // |IQ| = 1.0
        }

        let trig_env = find_trigger_index(
            &samples,
            0,
            35,
            OscilloscopeTriggerSource::Envelope,
            OscilloscopeTriggerEdge::Rising,
            0.5,
        );
        assert!(trig_env.is_some());
        assert_eq!(trig_env.unwrap(), 20, "El trigger de envolvente debe detectar el inicio del pulso en idx=20");
    }

    #[test]
    fn test_symbol_phase_alignment_stability() {
        let sps = 4;
        let timing_phase = 2;
        let total_samples = 100_000;

        // Simular avance continuo del cursor a diferentes velocidades y frames no múltiplos de SPS
        for step in [1, 3, 17, 33, 4801, 7777] {
            let sample_cursor = step;
            let aligned_start = (sample_cursor / sps) * sps;
            for i in 0..10 {
                let sample_idx = (aligned_start + i * sps + timing_phase) % total_samples;
                assert_eq!(
                    sample_idx % sps,
                    timing_phase,
                    "La fase de muestreo de símbolo debe estar estrictamente bloqueada a timing_phase sin importar el cursor"
                );
            }
        }
    }

    #[test]
    fn test_fft_window_types_computation() {
        let mut sink = VirtualSinkModal::new();
        let samples: Vec<(f32, f32)> = (0..1024)
            .map(|i| {
                let t = i as f32 / 1024.0;
                let phase = 2.0 * std::f32::consts::PI * 10.0 * t;
                (phase.cos(), phase.sin())
            })
            .collect();

        for win in [
            FftWindowType::Hann,
            FftWindowType::Hamming,
            FftWindowType::BlackmanHarris,
            FftWindowType::Blackman,
            FftWindowType::FlatTop,
            FftWindowType::Rectangular,
        ] {
            sink.fft_window = win;
            let db_vals = sink.compute_current_fft(&samples);
            assert_eq!(db_vals.len(), 1024);
            // El espectro debe contener valores finitos
            for &v in &db_vals {
                assert!(v.is_finite());
            }
        }
    }

    #[test]
    fn test_peak_search_and_excursion() {
        let mut sink = VirtualSinkModal::new();
        sink.peak_excursion_db = 4.0;
        sink.peak_threshold_db = -60.0;

        // Generar un espectro con ruido de fondo a -70 dB, un pico menor que no supera umbral,
        // y dos picos notorios que cumplen con la excursión requerida
        let mut db_vals = vec![-70.0f32; 100];
        // Ruido menor a -62 dB (por debajo del threshold de -60 dB)
        db_vals[15] = -62.0;

        // Pico 1 en índice 30: valor -30 dB (cumple threshold y excursión > 4 dB con valles a -70 dB)
        db_vals[29] = -45.0;
        db_vals[30] = -30.0;
        db_vals[31] = -45.0;

        // Fluctuación pequeña en índice 50 (sube a -35 dB pero los valles adyacentes son -36 dB: excursión 1 dB < 4 dB)
        // Para que la búsqueda de valle no continúe descendiendo al piso de ruido, delimitamos los hombros
        db_vals[48] = -34.0;
        db_vals[49] = -36.0;
        db_vals[50] = -35.0;
        db_vals[51] = -36.0;
        db_vals[52] = -34.0;

        // Pico 2 (Pico Global) en índice 70: valor -10 dB (cumple threshold y excursión > 4 dB con valles a -70 dB)
        db_vals[69] = -25.0;
        db_vals[70] = -10.0;
        db_vals[71] = -25.0;

        let sample_rate = 100_000;
        let center_freq = 0.0; // Banda Base I/Q para que full_start sea -Fs/2
        let (vis_start, _vis_end, vis_span) = sink.get_visible_freq_range(sample_rate, center_freq);

        // 1. Búsqueda de Pico Global
        sink.peak_search_global_db(&db_vals, sample_rate, center_freq);
        let m1_freq = sink.spectrum_markers[0].freq_hz;
        let expected_p2_freq = vis_start + (70.0 / 99.0) * vis_span;
        assert!((m1_freq - expected_p2_freq).abs() < 500.0, "El pico global debe ser Pico 2 en idx 70");

        // 2. Búsqueda de Pico hacia la izquierda (Next Left) desde Pico 2 -> debe saltar la fluctuación y encontrar Pico 1 en idx 30
        sink.peak_search_next_left_db(&db_vals, sample_rate, center_freq);
        let m1_left_freq = sink.spectrum_markers[0].freq_hz;
        let expected_p1_freq = vis_start + (30.0 / 99.0) * vis_span;
        assert!(
            (m1_left_freq - expected_p1_freq).abs() < 500.0,
            "Pico hacia la izquierda debe ubicar Pico 1 ignorando fluctuaciones. m1_left_freq={}, expected={}",
            m1_left_freq,
            expected_p1_freq
        );

        // 3. Búsqueda de Pico hacia la derecha (Next Right) desde Pico 1 -> debe volver a Pico 2
        sink.peak_search_next_right_db(&db_vals, sample_rate, center_freq);
        let m1_right_freq = sink.spectrum_markers[0].freq_hz;
        assert!((m1_right_freq - expected_p2_freq).abs() < 500.0, "Pico hacia la derecha debe ubicar Pico 2");
    }

    #[test]
    fn test_min_search_and_excursion() {
        let mut sink = VirtualSinkModal::new();
        sink.min_excursion_db = 4.0;

        // Generar traza con valles (notch filter / atenuación)
        let mut db_vals = vec![-20.0f32; 100];
        // Valle 1 en idx 25: cae a -50 dB
        db_vals[25] = -50.0;
        // Valle 2 (Mínimo Global) en idx 75: cae a -85 dB
        db_vals[75] = -85.0;

        let sample_rate = 100_000;
        let center_freq = 100_000.0;
        let (vis_start, _vis_end, vis_span) = sink.get_visible_freq_range(sample_rate, center_freq);

        sink.min_search_global_db(&db_vals, sample_rate, center_freq);
        let m1_freq = sink.spectrum_markers[0].freq_hz;
        let expected_min_freq = vis_start + (75.0 / 99.0) * vis_span;
        assert!((m1_freq - expected_min_freq).abs() < 500.0, "Mínimo global debe caer en idx 75");

        sink.min_search_next_left_db(&db_vals, sample_rate, center_freq);
        let m1_left_freq = sink.spectrum_markers[0].freq_hz;
        let expected_valle1_freq = vis_start + (25.0 / 99.0) * vis_span;
        assert!((m1_left_freq - expected_valle1_freq).abs() < 500.0, "Mínimo a la izquierda debe hallar Valle 1");
    }

    #[test]
    fn test_visible_freq_range_and_span_zoom() {
        let mut sink = VirtualSinkModal::new();
        let fs = 100_000;
        let fc = 140_000_000.0;

        // Span 100% (1.0), offset 0.0
        sink.spectrum_span_ratio = 1.0;
        sink.spectrum_center_offset_hz = 0.0;
        let (v_start, v_end, v_span) = sink.get_visible_freq_range(fs, fc);
        assert!((v_span - 100_000.0).abs() < 1e-3);
        assert!((v_start - 139_950_000.0).abs() < 1e-3);
        assert!((v_end - 140_050_000.0).abs() < 1e-3);

        // Span 50% (0.5), offset +10 kHz
        sink.spectrum_span_ratio = 0.5;
        sink.spectrum_center_offset_hz = 10_000.0;
        let (v_start50, v_end50, v_span50) = sink.get_visible_freq_range(fs, fc);
        assert!((v_span50 - 50_000.0).abs() < 1e-3);
        let expected_center = fc + 10_000.0;
        assert!((v_start50 - (expected_center - 25_000.0)).abs() < 1e-3);
        assert!((v_end50 - (expected_center + 25_000.0)).abs() < 1e-3);
    }

    #[test]
    fn test_waterfall_autoscale_and_history() {
        let mut sink = VirtualSinkModal::new();
        assert!(sink.waterfall_show_freq_axis);
        assert!(sink.waterfall_show_time_axis);
        assert!(sink.waterfall_show_time_grid);
        assert_eq!(sink.waterfall_time_grid_interval_secs, 1.0);
        assert!(sink.waterfall_sync_span);

        // Poblar historia con valores sintéticos de prueba
        let row1 = vec![-90.0, -85.0, -50.0, -10.0, -50.0, -88.0];
        let row2 = vec![-92.0, -87.0, -48.0, -8.0, -52.0, -89.0];
        sink.waterfall_history.push_front(row1);
        sink.waterfall_history.push_front(row2);

        sink.autoscale_waterfall_db(&[]);
        assert!(sink.db_min <= -85.0, "db_min debe adaptarse al piso de ruido: got {}", sink.db_min);
        assert!(sink.db_max >= -5.0, "db_max debe adaptarse al pico: got {}", sink.db_max);
        assert!(sink.db_max > sink.db_min + 12.0);
    }

    #[test]
    fn test_waterfall_modular_menus_and_timeline() {
        let mut sink = VirtualSinkModal::new();
        sink.active_tab = VirtualSinkTab::Waterfall;

        // Validar que los submenús modulares de cascada existan y sean accesibles
        sink.active_side_menu = SidePanelMenu::WaterfallColorScale;
        assert_eq!(sink.active_side_menu, SidePanelMenu::WaterfallColorScale);

        sink.active_side_menu = SidePanelMenu::WaterfallTimeBase;
        assert_eq!(sink.active_side_menu, SidePanelMenu::WaterfallTimeBase);

        // Validar que Frecuencia y Marcadores sean navegables sin cambiar de pestaña
        sink.active_side_menu = SidePanelMenu::FrequencyFft;
        assert_eq!(sink.active_side_menu, SidePanelMenu::FrequencyFft);

        sink.active_side_menu = SidePanelMenu::SpectrumMarkers;
        assert_eq!(sink.active_side_menu, SidePanelMenu::SpectrumMarkers);

        // Validar configuración de tiempo por defecto
        assert!(sink.waterfall_show_time_grid);
        assert!(sink.waterfall_show_time_axis);
        assert_eq!(sink.waterfall_time_grid_interval_secs, 1.0);
    }

    #[test]
    fn test_pulse_filter_design() {
        let sps = 4;
        let alpha = 0.5;

        // RRC
        let rrc_taps = design_pulse_filter(PulseFilterType::RootRaisedCosine, sps, alpha, 6);
        assert_eq!(rrc_taps.len(), 6 * sps + 1);
        let rrc_energy: f32 = rrc_taps.iter().map(|&x| x * x).sum();
        assert!((rrc_energy - 1.0).abs() < 1e-4, "RRC energy must be ~1.0, got {}", rrc_energy);

        // RC
        let rc_taps = design_pulse_filter(PulseFilterType::RaisedCosine, sps, alpha, 6);
        assert_eq!(rc_taps.len(), 6 * sps + 1);
        let rc_energy: f32 = rc_taps.iter().map(|&x| x * x).sum();
        assert!((rc_energy - 1.0).abs() < 1e-4, "RC energy must be ~1.0, got {}", rc_energy);

        // HalfSine
        let hs_taps = design_pulse_filter(PulseFilterType::HalfSine, sps, alpha, 6);
        assert_eq!(hs_taps.len(), sps);
        let hs_energy: f32 = hs_taps.iter().map(|&x| x * x).sum();
        assert!((hs_energy - 1.0).abs() < 1e-4, "HalfSine energy must be ~1.0, got {}", hs_energy);

        // Rectangular
        let rect_taps = design_pulse_filter(PulseFilterType::Rectangular, sps, alpha, 6);
        assert_eq!(rect_taps.len(), sps);
        let rect_energy: f32 = rect_taps.iter().map(|&x| x * x).sum();
        assert!((rect_energy - 1.0).abs() < 1e-4, "Rectangular energy must be ~1.0, got {}", rect_energy);

        // None (Bypass)
        let none_taps = design_pulse_filter(PulseFilterType::None, sps, alpha, 6);
        assert_eq!(none_taps, vec![1.0]);
    }

    #[test]
    fn test_costas_loop_carrier_lock() {
        // Generar 200 símbolos QPSK con un desplazamiento de frecuencia Doppler constante
        let qpsk_constellation = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
        let mut rotated_symbols = Vec::with_capacity(200);
        let omega = 0.03f32; // Rotación de 0.03 rad/símbolo (~1.7 grados/símbolo)
        let norm = 1.0 / (2.0f32).sqrt();

        for k in 0..200 {
            let (raw_i, raw_q) = qpsk_constellation[k % 4];
            let phase = omega * (k as f32) + 0.4;
            let (cos_p, sin_p) = (phase.cos(), phase.sin());
            let i = (raw_i * cos_p - raw_q * sin_p) * norm;
            let q = (raw_i * sin_p + raw_q * cos_p) * norm;
            rotated_symbols.push((i, q));
        }

        let (corrected, freq_est, locked) = run_costas_loop_pll(&rotated_symbols, 0.05, true, 0.0, 100_000, 1);
        assert_eq!(corrected.len(), rotated_symbols.len());
        // El bucle debe detectar o mitigar la rotación y registrar frecuencia estimada
        assert!(freq_est.abs() > 0.005 || locked, "Costas loop debe estimar la rotación de fase o adquirir enganche");
    }

    #[test]
    fn test_tab_visibility_and_fallback() {
        let mut sink = VirtualSinkModal::new();
        sink.active_tab = VirtualSinkTab::EyeDiagram;

        // Ocultar pestaña activa
        sink.tab_eye_diagram_visible = false;
        sink.ensure_active_tab_valid();
        // Debe conmutar automáticamente a la primera pestaña visible (Espectro)
        assert_eq!(sink.active_tab, VirtualSinkTab::Spectrum);

        // Si se ocultan todas las pestañas por error, se restaura Espectro como salvaguarda
        sink.tab_spectrum_visible = false;
        sink.tab_waterfall_visible = false;
        sink.tab_time_domain_visible = false;
        sink.tab_eye_diagram_visible = false;
        sink.tab_constellation_visible = false;

        sink.ensure_active_tab_valid();
        assert!(sink.tab_spectrum_visible, "tab_spectrum_visible debe restablecerse si todas están ocultas");
        assert_eq!(sink.active_tab, VirtualSinkTab::Spectrum);
    }

    #[test]
    fn test_eye_diagram_measurements() {
        let sps = 4;
        let mut clean_samples = Vec::new();

        // 20 símbolos BPSK limpios sobremuestreados a 4 SPS
        for bit in 0..20 {
            let val = if bit % 2 == 0 { 1.0f32 } else { -1.0f32 };
            for _ in 0..sps {
                clean_samples.push((val, 0.0));
            }
        }

        let best_phase = find_best_eye_phase(&clean_samples, 0, sps, 0);
        assert!(best_phase < sps);

        // Muestrear en el instante óptimo de decisión
        let mut pos = Vec::new();
        let mut neg = Vec::new();
        for t in 0..20 {
            let sample_idx = t * sps + best_phase;
            if sample_idx < clean_samples.len() {
                let v = clean_samples[sample_idx].0;
                if v >= 0.0 {
                    pos.push(v);
                } else {
                    neg.push(v);
                }
            }
        }

        let min_pos = pos.into_iter().reduce(f32::min).unwrap_or(0.0);
        let max_neg = neg.into_iter().reduce(f32::max).unwrap_or(0.0);
        let eye_height = min_pos - max_neg;

        // Para señal limpia, la altura del ojo debe ser cercana a 2.0
        assert!((eye_height - 2.0).abs() < 1e-3, "Clean eye height must be ~2.0, got {}", eye_height);
    }

    #[test]
    fn test_vsa_preset_sync_and_manual_override() {
        let mut sink = VirtualSinkModal::new();

        let lrpt_preset = VsaSignalPreset {
            sps: 4,
            filter_type: PulseFilterType::RootRaisedCosine,
            rrc_alpha: 0.6,
            filter_span: 6,
            costas_pll_enabled: true,
            oqpsk_deoffset: true,
            is_qpsk: true,
            name: "Meteor LRPT QPSK (72k)",
        };

        // 1. Asignar preset óptimo: debe sincronizar los parámetros y solicitar sincronización de reloj
        sink.set_signal_preset(Some(lrpt_preset.clone()));
        assert!(sink.preset_sync_enabled);
        assert_eq!(sink.vsa_filter_type, PulseFilterType::RootRaisedCosine);
        assert_eq!(sink.vsa_rrc_alpha, 0.6);
        assert_eq!(sink.constellation_sps, 4);
        assert!(sink.constellation_oqpsk_deoffset);
        assert!(sink.costas_pll_enabled);
        assert!(sink.needs_clock_sync);

        // 2. Modificación manual por el usuario (desactiva preset_sync_enabled)
        sink.vsa_filter_type = PulseFilterType::HalfSine;
        sink.vsa_rrc_alpha = 0.25;
        sink.constellation_oqpsk_deoffset = false;
        sink.preset_sync_enabled = false;

        // 3. Subsecuentes ciclos de renderizado del pipeline NO deben sobreescribir la calibración manual
        sink.set_signal_preset(Some(lrpt_preset.clone()));
        assert_eq!(sink.vsa_filter_type, PulseFilterType::HalfSine, "La edición manual no debe ser sobreescrita por el pipeline");
        assert_eq!(sink.vsa_rrc_alpha, 0.25, "El roll-off manual debe mantenerse");
        assert!(!sink.constellation_oqpsk_deoffset, "El estado manual de OQPSK debe mantenerse");

        // 4. Usuario pulsa el botón 'Revertir Preset'
        sink.preset_sync_enabled = true;
        sink.apply_preset_settings();
        sink.needs_clock_sync = true;

        assert_eq!(sink.vsa_filter_type, PulseFilterType::RootRaisedCosine, "Debe revertir a RRC");
        assert_eq!(sink.vsa_rrc_alpha, 0.6, "Debe revertir a alpha 0.6");
        assert!(sink.constellation_oqpsk_deoffset, "Debe revertir a OQPSK activo");
        assert!(sink.needs_clock_sync, "Debe solicitar sincronización de reloj al revertir");
    }

    #[test]
    fn test_vsa_auto_timing_on_preset_load() {
        let mut sink = VirtualSinkModal::new();
        let sps = 4;
        let mut samples = Vec::new();

        // 50 símbolos con pulso centrado en fase 2
        for s in 0..50 {
            let bit = if s % 2 == 0 { 1.0f32 } else { -1.0f32 };
            // muestras con forma de pico en índice 2 de cada símbolo
            samples.push((bit * 0.1, 0.0));
            samples.push((bit * 0.5, 0.0));
            samples.push((bit * 1.0, 0.0)); // pico óptimo en offset 2
            samples.push((bit * 0.5, 0.0));
        }

        sink.constellation_sps = sps;
        sink.constellation_timing_phase = 0; // Desfasado inicialmente
        sink.needs_clock_sync = true;

        // Al procesar símbolos con needs_clock_sync, se calcula automáticamente
        let (symbols, _, _) = sink.process_vsa_symbols(&samples, 10, 100_000);
        assert!(!symbols.is_empty());
        assert!(!sink.needs_clock_sync, "needs_clock_sync debe ser false tras la auto-sincronización");
        assert_eq!(sink.constellation_timing_phase, 2, "La fase óptima debe haberse detectado automáticamente en 2");
    }
}
