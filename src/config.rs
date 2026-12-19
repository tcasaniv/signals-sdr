use crate::theme::AppTheme;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub use signal_instrument::config::{ThemeId, WaterfallPalette};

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
