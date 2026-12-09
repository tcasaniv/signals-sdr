use crate::theme::AppTheme;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeId {
    // Temas Oscuros
    #[default]
    SignalsSlate,
    CyberCyan,
    CrtPhosphor,
    SolarizedDark,
    NordDark,
    AmberRadar,
    // Temas Claros
    SignalsCrisp,
    SolarizedLight,
    NordLight,
    PaperLab,
    EmeraldClean,
}

impl ThemeId {
    pub const fn is_dark(&self) -> bool {
        matches!(
            self,
            Self::SignalsSlate
                | Self::CyberCyan
                | Self::CrtPhosphor
                | Self::SolarizedDark
                | Self::NordDark
                | Self::AmberRadar
        )
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::SignalsSlate => "Signals Slate (Predeterminado)",
            Self::CyberCyan => "Cyber Cyan (Satelital)",
            Self::CrtPhosphor => "CRT Phosphor Green (Laboratorio)",
            Self::SolarizedDark => "Solarized Dark (Precisión)",
            Self::NordDark => "Nord Dark (Ártico)",
            Self::AmberRadar => "Amber Radar (Radar Vintage)",
            Self::SignalsCrisp => "Signals Crisp (Predeterminado)",
            Self::SolarizedLight => "Solarized Light (Cálido)",
            Self::NordLight => "Nord Snow (Nieve)",
            Self::PaperLab => "Paper Lab (Alto Contraste)",
            Self::EmeraldClean => "Emerald Clean (Esmeralda)",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            Self::SignalsSlate => "Azul marino moderno con alta definición y contraste equilibrado.",
            Self::CyberCyan => "Acentos cian brillante sobre negro espacial para misiones satelitales.",
            Self::CrtPhosphor => "Estilo instrumental de fósforo verde P31 tipo osciloscopio analógico.",
            Self::SolarizedDark => "Paleta clásica de precisión con reducción ergonómica de fatiga ocular.",
            Self::NordDark => "Tonos nórdicos glaciales con acentos azul hielo elegantes.",
            Self::AmberRadar => "Tonos cálidos de tubo de radar militar y receptores de onda corta.",
            Self::SignalsCrisp => "Blanco puro con bordes definidos, textos oscuros y trazas de alto contraste.",
            Self::SolarizedLight => "Fondo crema-pergamino cálido sin destellos agresivos.",
            Self::NordLight => "Paleta clara suave inspirada en la bruma y nieve ártica.",
            Self::PaperLab => "Contraste extremo para proyecciones, aulas o laboratorios iluminados.",
            Self::EmeraldClean => "Tonos esmeralda frescos con alta claridad tipográfica.",
        }
    }

    pub fn all_dark() -> &'static [ThemeId] {
        &[
            ThemeId::SignalsSlate,
            ThemeId::CyberCyan,
            ThemeId::CrtPhosphor,
            ThemeId::SolarizedDark,
            ThemeId::NordDark,
            ThemeId::AmberRadar,
        ]
    }

    pub fn all_light() -> &'static [ThemeId] {
        &[
            ThemeId::SignalsCrisp,
            ThemeId::SolarizedLight,
            ThemeId::NordLight,
            ThemeId::PaperLab,
            ThemeId::EmeraldClean,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum WaterfallPalette {
    #[default]
    Turbo,
    ClassicJet,
    Viridis,
    Plasma,
    PhosphorGreen,
    Inferno,
}

impl WaterfallPalette {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Turbo => "Google Turbo (Perceptual)",
            Self::ClassicJet => "SDR# Clásico (Jet)",
            Self::Viridis => "Viridis (Científico)",
            Self::Plasma => "Plasma (Vibrante)",
            Self::PhosphorGreen => "Verde Fósforo CRT",
            Self::Inferno => "Inferno (Térmico)",
        }
    }

    pub fn all() -> &'static [WaterfallPalette] {
        &[
            Self::Turbo,
            Self::ClassicJet,
            Self::Viridis,
            Self::Plasma,
            Self::PhosphorGreen,
            Self::Inferno,
        ]
    }

    #[inline]
    pub fn color(&self, t: f32) -> [u8; 4] {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Turbo => {
                // Aproximación polinómica suave de Google Turbo
                let r = (34.61 + t * (1172.0 + t * (-8971.0 + t * (27196.0 + t * (-38753.0 + t * 20743.0))))).clamp(0.0, 255.0) as u8;
                let g = (23.31 + t * (557.3 + t * (1225.0 + t * (-6380.0 + t * (10800.0 + t * -6243.0))))).clamp(0.0, 255.0) as u8;
                let b = (27.2 + t * (3211.0 + t * (-15328.0 + t * (27840.0 + t * (-22569.0 + t * 6839.0))))).clamp(0.0, 255.0) as u8;
                [r, g, b, 255]
            }
            Self::ClassicJet => {
                if t < 0.20 {
                    let f = t / 0.20;
                    [(12.0 * (1.0 - f)) as u8, (16.0 + 104.0 * f) as u8, (48.0 + 162.0 * f) as u8, 255]
                } else if t < 0.45 {
                    let f = (t - 0.20) / 0.25;
                    [(20.0 * f) as u8, (120.0 + 70.0 * f) as u8, (210.0 - 130.0 * f) as u8, 255]
                } else if t < 0.70 {
                    let f = (t - 0.45) / 0.25;
                    [(20.0 + 225.0 * f) as u8, (190.0 + 20.0 * f) as u8, (80.0 - 60.0 * f) as u8, 255]
                } else if t < 0.90 {
                    let f = (t - 0.70) / 0.20;
                    [(245.0 - 5.0 * f) as u8, (210.0 - 160.0 * f) as u8, 20, 255]
                } else {
                    let f = (t - 0.90) / 0.10;
                    [(240.0 + 15.0 * f) as u8, (50.0 + 205.0 * f) as u8, (20.0 + 220.0 * f) as u8, 255]
                }
            }
            Self::Viridis => {
                // Mapa Viridis perceptualmente uniforme
                if t < 0.25 {
                    let f = t / 0.25;
                    [(68.0 - 20.0 * f) as u8, (1.0 + 83.0 * f) as u8, (84.0 + 60.0 * f) as u8, 255]
                } else if t < 0.50 {
                    let f = (t - 0.25) / 0.25;
                    [(48.0 - 17.0 * f) as u8, (84.0 + 56.0 * f) as u8, (144.0 - 2.0 * f) as u8, 255]
                } else if t < 0.75 {
                    let f = (t - 0.50) / 0.25;
                    [(31.0 + 80.0 * f) as u8, (140.0 + 47.0 * f) as u8, (142.0 - 60.0 * f) as u8, 255]
                } else {
                    let f = (t - 0.75) / 0.25;
                    [(111.0 + 142.0 * f) as u8, (187.0 + 45.0 * f) as u8, (82.0 - 44.0 * f) as u8, 255]
                }
            }
            Self::Plasma => {
                // Mapa Plasma
                if t < 0.25 {
                    let f = t / 0.25;
                    [(13.0 + 71.0 * f) as u8, (8.0 + 10.0 * f) as u8, (135.0 + 42.0 * f) as u8, 255]
                } else if t < 0.50 {
                    let f = (t - 0.25) / 0.25;
                    [(84.0 + 97.0 * f) as u8, (18.0 + 46.0 * f) as u8, (177.0 - 67.0 * f) as u8, 255]
                } else if t < 0.75 {
                    let f = (t - 0.50) / 0.25;
                    [(181.0 + 48.0 * f) as u8, (64.0 + 72.0 * f) as u8, (110.0 - 75.0 * f) as u8, 255]
                } else {
                    let f = (t - 0.75) / 0.25;
                    [(229.0 + 11.0 * f) as u8, (136.0 + 115.0 * f) as u8, (35.0 + 1.0 * f) as u8, 255]
                }
            }
            Self::PhosphorGreen => {
                // Monocromático verde fósforo P31
                let g = (t * 255.0) as u8;
                let r = ((t - 0.7).max(0.0) / 0.3 * 220.0) as u8;
                let b = ((t - 0.85).max(0.0) / 0.15 * 200.0) as u8;
                [r, g, b, 255]
            }
            Self::Inferno => {
                // Térmico negro a amarillo fuego
                if t < 0.25 {
                    let f = t / 0.25;
                    [(87.0 * f) as u8, (12.0 * f) as u8, (80.0 * f) as u8, 255]
                } else if t < 0.50 {
                    let f = (t - 0.25) / 0.25;
                    [(87.0 + 100.0 * f) as u8, (12.0 + 40.0 * f) as u8, (80.0 - 45.0 * f) as u8, 255]
                } else if t < 0.75 {
                    let f = (t - 0.50) / 0.25;
                    [(187.0 + 62.0 * f) as u8, (52.0 + 95.0 * f) as u8, (35.0 - 25.0 * f) as u8, 255]
                } else {
                    let f = (t - 0.75) / 0.25;
                    [(249.0 + 3.0 * f) as u8, (147.0 + 108.0 * f) as u8, (10.0 + 140.0 * f) as u8, 255]
                }
            }
        }
    }
}

fn default_active_theme() -> ThemeId {
    ThemeId::SignalsSlate
}

fn default_last_dark() -> ThemeId {
    ThemeId::SignalsSlate
}

fn default_last_light() -> ThemeId {
    ThemeId::SignalsCrisp
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub is_dark_mode: bool,
    pub default_output_dir: PathBuf,
    #[serde(default)]
    pub soapy_search_path: Option<String>,
    #[serde(default = "default_active_theme")]
    pub active_theme: ThemeId,
    #[serde(default = "default_last_dark")]
    pub last_dark_theme: ThemeId,
    #[serde(default = "default_last_light")]
    pub last_light_theme: ThemeId,
    #[serde(default)]
    pub waterfall_palette: WaterfallPalette,
}

impl Default for AppConfig {
    fn default() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        let default_dir = dirs::document_dir()
            .map(|p| p.join("Signals_SDR"))
            .unwrap_or_else(|| PathBuf::from("Signals_SDR_Output"));

        #[cfg(target_arch = "wasm32")]
        let default_dir = PathBuf::from("Signals_SDR_Output");

        Self {
            is_dark_mode: true,
            default_output_dir: default_dir,
            soapy_search_path: None,
            active_theme: ThemeId::SignalsSlate,
            last_dark_theme: ThemeId::SignalsSlate,
            last_light_theme: ThemeId::SignalsCrisp,
            waterfall_palette: WaterfallPalette::Turbo,
        }
    }
}

impl AppConfig {
    pub fn current_theme(&self) -> AppTheme {
        AppTheme::with_palette(self.active_theme, self.waterfall_palette)
    }

    /// Obtiene y crea (si no existe) la subcarpeta organizada correspondiente a un pipeline
    pub fn get_pipeline_dir(&self, pipeline_slug: &str) -> PathBuf {
        let dir = self.default_output_dir.join(pipeline_slug);
        #[cfg(not(target_arch = "wasm32"))]
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    /// Asegura que la carpeta base y todas sus subcarpetas existan en el sistema de archivos
    pub fn ensure_directories_exist(&self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = std::fs::create_dir_all(&self.default_output_dir);
            let pipelines = [
                "noaa_apt",
                "meteor_lrpt",
                "iss_sstv",
                "generic_sstv",
                "generic_fm",
                "generic_am",
                "generic_iq",
            ];
            for slug in pipelines {
                let _ = std::fs::create_dir_all(self.default_output_dir.join(slug));
            }
        }
    }

    /// Carga la configuración desde el disco o usa los valores predeterminados
    pub fn load() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let config_path = dirs::config_dir()
                .map(|p| p.join("Signals_SDR").join("config.json"));

            if let Some(path) = config_path {
                if let Ok(data) = std::fs::read_to_string(&path) {
                    if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&data) {
                        if cfg.active_theme.is_dark() != cfg.is_dark_mode {
                            if cfg.is_dark_mode {
                                cfg.active_theme = cfg.last_dark_theme;
                            } else {
                                cfg.active_theme = cfg.last_light_theme;
                            }
                        }
                        cfg.ensure_directories_exist();
                        cfg.apply_environment();
                        return cfg;
                    }
                }
            }
        }

        let default_cfg = Self::default();
        default_cfg.ensure_directories_exist();
        default_cfg.apply_environment();
        default_cfg
    }

    /// Auto-detecta la ruta de instalación de SoapySDR en ubicaciones conocidas del sistema
    pub fn find_system_soapy_path() -> Option<PathBuf> {
        #[cfg(all(not(target_arch = "wasm32"), target_os = "windows"))]
        {
            let mut candidates = Vec::new();

            // PothosSDR vía variable de entorno oficial POTHOS_ROOT
            if let Ok(pothos_root) = std::env::var("POTHOS_ROOT") {
                candidates.push(PathBuf::from(pothos_root).join("bin"));
            }

            // Carpetas estándar de ProgramFiles para PothosSDR
            if let Ok(pf) = std::env::var("ProgramFiles") {
                candidates.push(PathBuf::from(&pf).join("PothosSDR").join("bin"));
            }
            if let Ok(pf86) = std::env::var("ProgramFiles(x86)") {
                candidates.push(PathBuf::from(&pf86).join("PothosSDR").join("bin"));
            }

            if let Ok(userprofile) = std::env::var("USERPROFILE") {
                candidates.push(PathBuf::from(&userprofile).join("radioconda").join("Library").join("bin"));
                candidates.push(PathBuf::from(&userprofile).join("miniconda3").join("Library").join("bin"));
                candidates.push(PathBuf::from(&userprofile).join("anaconda3").join("Library").join("bin"));
                candidates.push(PathBuf::from(&userprofile).join("PothosSDR").join("bin"));
            }
            if let Ok(exe_path) = std::env::current_exe() {
                if let Some(parent) = exe_path.parent() {
                    candidates.push(parent.to_path_buf());
                }
            }

            // Rutas directas en C: y D: para PothosSDR y Radioconda
            candidates.push(PathBuf::from(r"C:\Program Files\PothosSDR\bin"));
            candidates.push(PathBuf::from(r"C:\Program Files (x86)\PothosSDR\bin"));
            candidates.push(PathBuf::from(r"C:\PothosSDR\bin"));
            candidates.push(PathBuf::from(r"D:\Program Files\PothosSDR\bin"));
            candidates.push(PathBuf::from(r"D:\PothosSDR\bin"));
            candidates.push(PathBuf::from(r"C:\Users\USUARIO\radioconda\Library\bin"));
            candidates.push(PathBuf::from(r"C:\radioconda\Library\bin"));
            candidates.push(PathBuf::from(r"C:\miniconda3\Library\bin"));
            candidates.push(PathBuf::from(r"C:\anaconda3\Library\bin"));

            for cand in candidates {
                if cand.exists() && (cand.join("SoapySDR.dll").exists() || cand.join("SoapySDRUtil.exe").exists()) {
                    return Some(cand);
                }
            }
        }
        #[cfg(all(not(target_arch = "wasm32"), not(target_os = "windows")))]
        {
            let mut candidates = Vec::new();
            if let Ok(appdir) = std::env::var("APPDIR") {
                candidates.push(PathBuf::from(appdir).join("usr").join("lib"));
            }
            if let Ok(home) = std::env::var("HOME") {
                let home_path = PathBuf::from(home);
                candidates.push(home_path.join("radioconda").join("lib"));
                candidates.push(home_path.join("radioconda").join("bin"));
                candidates.push(home_path.join("miniconda3").join("lib"));
                candidates.push(home_path.join("anaconda3").join("lib"));
                candidates.push(home_path.join(".local").join("lib"));
            }
            candidates.push(PathBuf::from("/usr/lib64"));
            candidates.push(PathBuf::from("/usr/lib/x86_64-linux-gnu"));
            candidates.push(PathBuf::from("/usr/lib/aarch64-linux-gnu"));
            candidates.push(PathBuf::from("/usr/lib"));
            candidates.push(PathBuf::from("/usr/local/lib64"));
            candidates.push(PathBuf::from("/usr/local/lib"));
            candidates.push(PathBuf::from("/opt/radioconda/lib"));
            candidates.push(PathBuf::from("/opt/homebrew/lib"));

            for cand in candidates {
                if Self::has_unix_soapy_binaries(&cand) {
                    return Some(cand);
                }
            }
        }
        None
    }

    #[cfg(all(not(target_arch = "wasm32"), not(target_os = "windows")))]
    fn has_unix_soapy_binaries(dir: &std::path::Path) -> bool {
        if !dir.is_dir() {
            return false;
        }
        if dir.join("libSoapySDR.so").exists()
            || dir.join("libSoapySDR.dylib").exists()
            || dir.join("SoapySDRUtil").exists()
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

    /// Inyecta la ruta de búsqueda de SoapySDR a la variable de entorno PATH y al cargador de Windows
    pub fn apply_environment(&self) {
        #[cfg(all(not(target_arch = "wasm32"), target_os = "windows"))]
        {
            let resolved_path = self.soapy_search_path.as_ref()
                .map(PathBuf::from)
                .or_else(Self::find_system_soapy_path);

            if let Some(path) = resolved_path {
                if path.is_dir() {
                    let path_str = path.display().to_string();
                    if let Ok(current_path) = std::env::var("PATH") {
                        // Limpiar cualquier otra ruta de SoapySDR y anteponer la seleccionada
                        let filtered_entries: Vec<&str> = current_path
                            .split(';')
                            .filter(|p| {
                                let l = p.trim().to_lowercase();
                                !l.is_empty() && !l.eq_ignore_ascii_case(&path_str)
                            })
                            .collect();
                        let new_path = format!("{};{}", path_str, filtered_entries.join(";"));
                        std::env::set_var("PATH", new_path);
                    }

                    // Registrar directorio en el cargador dinámico de Windows (kernel32!SetDllDirectoryW)
                    use std::os::windows::ffi::OsStrExt;
                    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
                    extern "system" {
                        fn SetDllDirectoryW(lpPathName: *const u16) -> i32;
                    }
                    unsafe {
                        SetDllDirectoryW(wide.as_ptr());
                    }

                    // Configurar SOAPY_SDR_ROOT para que Soapy cargue los módulos específicos de esta distribución
                    if let Some(parent) = path.parent() {
                        let root = if path.ends_with("bin") && parent.ends_with("Library") {
                            parent.parent().unwrap_or(parent)
                        } else {
                            parent
                        };
                        std::env::set_var("SOAPY_SDR_ROOT", root.display().to_string());
                    }
                }
            }
        }
        #[cfg(all(not(target_arch = "wasm32"), not(target_os = "windows")))]
        {
            let resolved_path = self.soapy_search_path.as_ref()
                .map(PathBuf::from)
                .filter(|p| p.is_dir())
                .or_else(Self::find_system_soapy_path);

            if let Some(path) = resolved_path {
                if path.is_dir() {
                    if let Some(current_path) = std::env::var_os("PATH") {
                        let mut paths: Vec<PathBuf> = std::env::split_paths(&current_path)
                            .filter(|p| p != &path)
                            .collect();
                        paths.insert(0, path.clone());
                        if let Ok(new_path) = std::env::join_paths(paths) {
                            std::env::set_var("PATH", new_path);
                        }
                    }
                    // Si existe una subcarpeta SoapySDR/modules* o el usuario eligió una carpeta de módulos,
                    // registrarla en SOAPY_SDR_PLUGIN_PATH para que libSoapySDR cargue los drivers.
                    let soapy_subdir = path.join("SoapySDR");
                    if soapy_subdir.is_dir() {
                        std::env::set_var("SOAPY_SDR_PLUGIN_PATH", soapy_subdir.display().to_string());
                    }
                }
            }
        }
    }

    /// Guarda la configuración actual en el disco
    pub fn save(&self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(mut path) = dirs::config_dir() {
            path = path.join("Signals_SDR");
            let _ = std::fs::create_dir_all(&path);
            let file_path = path.join("config.json");
            if let Ok(serialized) = serde_json::to_string_pretty(self) {
                let _ = std::fs::write(file_path, serialized);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config_properties() {
        let cfg = AppConfig::default();
        assert!(cfg.default_output_dir.to_string_lossy().contains("Signals_SDR"));
        assert!(cfg.soapy_search_path.is_none());
        assert_eq!(cfg.active_theme, ThemeId::SignalsSlate);
        assert_eq!(cfg.last_dark_theme, ThemeId::SignalsSlate);
        assert_eq!(cfg.last_light_theme, ThemeId::SignalsCrisp);
        assert_eq!(cfg.waterfall_palette, WaterfallPalette::Turbo);
    }

    #[test]
    fn test_theme_id_properties() {
        let dark_themes = ThemeId::all_dark();
        assert_eq!(dark_themes.len(), 6);
        for &t in dark_themes {
            assert!(t.is_dark(), "El tema {:?} debería ser oscuro", t);
            assert!(!t.display_name().is_empty());
            assert!(!t.description().is_empty());
            let app_th = AppTheme::new(t);
            assert!(app_th.is_dark());
            let sw = app_th.swatch_colors();
            assert_eq!(sw.len(), 6);
        }

        let light_themes = ThemeId::all_light();
        assert_eq!(light_themes.len(), 5);
        for &t in light_themes {
            assert!(!t.is_dark(), "El tema {:?} debería ser claro", t);
            assert!(!t.display_name().is_empty());
            assert!(!t.description().is_empty());
            let app_th = AppTheme::new(t);
            assert!(!app_th.is_dark());
            let sw = app_th.swatch_colors();
            assert_eq!(sw.len(), 6);
        }
    }

    #[test]
    fn test_waterfall_palettes() {
        let palettes = WaterfallPalette::all();
        assert_eq!(palettes.len(), 6);
        for &p in palettes {
            assert!(!p.name().is_empty());
            for t_val in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
                let col = p.color(t_val);
                assert_eq!(col[3], 255);
            }
        }
    }

    #[test]
    fn test_config_serde_backward_compat() {
        let old_json = r#"{
            "is_dark_mode": false,
            "default_output_dir": "Signals_SDR_Output"
        }"#;

        let mut cfg: AppConfig = serde_json::from_str(old_json).expect("Debe deserializar con compatibilidad");
        if cfg.active_theme.is_dark() != cfg.is_dark_mode {
            if cfg.is_dark_mode {
                cfg.active_theme = cfg.last_dark_theme;
            } else {
                cfg.active_theme = cfg.last_light_theme;
            }
        }
        assert!(!cfg.is_dark_mode);
        assert_eq!(cfg.active_theme, ThemeId::SignalsCrisp);
        assert_eq!(cfg.waterfall_palette, WaterfallPalette::Turbo);
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn test_system_soapy_detection_or_fallback() {
        let _ = AppConfig::find_system_soapy_path();
        let cfg = AppConfig::default();
        cfg.apply_environment();
    }
}
