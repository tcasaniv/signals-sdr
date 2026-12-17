pub use rf_channels::types::*;
pub use rf_channels::effects;


pub struct ChannelEffectsState {
    pub active_tab: ChannelEffectsTab,
    pub params: ChannelSimulationParams,
    pub processed_iq: Vec<(f32, f32)>,
    pub is_dirty: bool,
    pub last_processing_ms: f32,
    pub spectrogram_state: crate::ui::spectrogram::SpectrogramState,
    /// true mientras se está calculando en background (WASM async / Desktop thread)
    pub is_computing: bool,
    /// Canal de retorno del cómputo asíncrono
    pub compute_result: std::sync::Arc<std::sync::Mutex<Option<(Vec<(f32, f32)>, f32)>>>,
    /// Bandera que indica si debe avanzarse automáticamente al Paso 4 de Transmisión al finalizar el cómputo
    pub pending_continue_to_tx: bool,
}

impl ChannelEffectsState {
    pub fn new_for_pipeline(pipeline_id: &str, default_carrier_mhz: f32) -> Self {
        let preset = ChannelPreset::default_for_pipeline(pipeline_id);
        Self {
            active_tab: ChannelEffectsTab::WithoutEffects,
            params: ChannelSimulationParams::from_preset(preset, default_carrier_mhz),
            processed_iq: Vec::new(),
            is_dirty: true,
            last_processing_ms: 0.0,
            spectrogram_state: crate::ui::spectrogram::SpectrogramState::default(),
            is_computing: false,
            compute_result: std::sync::Arc::new(std::sync::Mutex::new(None)),
            pending_continue_to_tx: false,
        }
    }

    /// Libera vectores pesados e imágenes de memoria cuando el pipeline está inactivo.
    pub fn release_memory(&mut self) {
        self.processed_iq.clear();
        self.processed_iq.shrink_to_fit();
        self.is_dirty = true;
        self.is_computing = false;
        self.pending_continue_to_tx = false;
        self.spectrogram_state.release_memory();
    }

    /// Recoge el resultado del cómputo asíncrono si está listo. Devuelve true si se actualizó.
    pub fn poll_compute_result(&mut self) -> bool {
        if let Ok(mut guard) = self.compute_result.try_lock() {
            if let Some((samples, elapsed_ms)) = guard.take() {
                self.processed_iq = samples;
                self.last_processing_ms = elapsed_ms;
                self.is_dirty = false;
                self.is_computing = false;
                return true;
            }
        }
        false
    }
}

impl Default for ChannelEffectsState {
    fn default() -> Self {
        Self::new_for_pipeline("generic_iq", 137.5)
    }
}
