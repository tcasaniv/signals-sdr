//! Abstracción transparente de diálogo de archivos para Escritorio (rfd nativo) y Web (rfd async / sandbox).

#[cfg(not(target_arch = "wasm32"))]
pub use rfd::FileDialog;

#[cfg(target_arch = "wasm32")]
use std::path::PathBuf;

#[cfg(target_arch = "wasm32")]
#[derive(Default, Debug, Clone)]
pub struct FileDialog;

#[cfg(target_arch = "wasm32")]
impl FileDialog {
    pub fn new() -> Self {
        Self
    }
    pub fn add_filter<S: AsRef<str>>(self, _name: &str, _extensions: &[S]) -> Self {
        self
    }
    pub fn set_file_name(self, _file_name: &str) -> Self {
        self
    }
    pub fn pick_file(self) -> Option<PathBuf> {
        None
    }
    pub fn pick_folder(self) -> Option<PathBuf> {
        None
    }
    pub fn save_file(self) -> Option<PathBuf> {
        None
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FileFilter {
    pub name: &'static str,
    pub extensions: &'static [&'static str],
}

pub const IQ_FILE_FILTERS: &[FileFilter] = &[
    FileFilter {
        name: "Todos los archivos (*.*)",
        extensions: &["*"],
    },
    FileFilter {
        name: "Todos los formatos I/Q, SigMF y WAV",
        extensions: &[
            "wav", "rf64", "raw", "bin", "iq", "sc16", "dat", "sc16q11", "sigmf-data", "sigmf-meta",
            "gr", "data", "grcomplex", "biniq", "cu8", "u8", "cs8", "cs12", "cs24", "cs32", "cf16", "cf64", "cfile", "fc32", "csv",
        ],
    },
    FileFilter {
        name: "SigMF Dataset (*.sigmf-data, *.sigmf-meta)",
        extensions: &["sigmf-data", "sigmf-meta"],
    },
    FileFilter {
        name: "Archivos WAV I/Q y RF64 (*.wav, *.rf64)",
        extensions: &["wav", "rf64"],
    },
    FileFilter {
        name: "Archivos RAW CU8 RTL-SDR (*.cu8, *.u8, *.bin, *.raw)",
        extensions: &["cu8", "u8", "bin", "raw"],
    },
    FileFilter {
        name: "Archivos RAW CS8 / Int8 HackRF (*.raw, *.cs8, *.bin, *.dat)",
        extensions: &["raw", "cs8", "bin", "dat"],
    },
    FileFilter {
        name: "Archivos RAW CS16 / SC16 USRP, bladeRF, Pluto (*.bin, *.raw, *.sc16, *.sc16q11)",
        extensions: &["bin", "raw", "sc16", "sc16q11"],
    },
    FileFilter {
        name: "Archivos RAW Float32 GNU Radio (*.iq, *.cfile, *.fc32, *.bin, *.raw, *.grcomplex)",
        extensions: &["iq", "cfile", "fc32", "bin", "raw", "grcomplex", "data"],
    },
    FileFilter {
        name: "Archivos CSV I/Q (*.csv, *.txt)",
        extensions: &["csv", "txt"],
    },
];

/// Selecciona un archivo de forma asíncrona tanto en Desktop como en WebAssembly (rfd).
/// En Web abre el selector nativo del navegador; en Desktop abre el explorador nativo.
#[cfg(not(target_arch = "wasm32"))]
pub fn pick_file_async<F>(filter_name: &'static str, extensions: &'static [&'static str], on_loaded: F)
where
    F: FnOnce(Option<(String, Vec<u8>)>) + Send + 'static,
{
    std::thread::spawn(move || {
        let mut dialog = rfd::FileDialog::new();
        dialog = dialog.add_filter("Todos los archivos (*.*)", &["*"]);
        dialog = dialog.add_filter(filter_name, extensions);
        if let Some(path) = dialog.pick_file() {
            let filename = path
                .file_name()
                .map(|f| f.to_string_lossy().to_string())
                .unwrap_or_else(|| path.display().to_string());
            if let Ok(bytes) = std::fs::read(&path) {
                on_loaded(Some((filename, bytes)));
                return;
            }
        }
        // Notificar cancelación al callback si el usuario canceló el diálogo o falló la lectura
        on_loaded(None);
    });
}

/// Selector de archivo con múltiples filtros seleccionables por el usuario.
#[cfg(not(target_arch = "wasm32"))]
pub fn pick_file_with_filters_async<F>(filters: &'static [FileFilter], on_loaded: F)
where
    F: FnOnce(Option<(String, Vec<u8>)>) + Send + 'static,
{
    std::thread::spawn(move || {
        let mut dialog = rfd::FileDialog::new();
        for f in filters {
            dialog = dialog.add_filter(f.name, f.extensions);
        }

        if let Some(path) = dialog.pick_file() {
            let filename = path
                .file_name()
                .map(|f| f.to_string_lossy().to_string())
                .unwrap_or_else(|| path.display().to_string());
            if let Ok(bytes) = std::fs::read(&path) {
                on_loaded(Some((filename, bytes)));
                return;
            }
        }
        // Notificar cancelación al callback si el usuario canceló el diálogo o falló la lectura
        on_loaded(None);
    });
}

#[cfg(target_arch = "wasm32")]
pub fn pick_file_with_filters_async<F>(_filters: &'static [FileFilter], on_loaded: F)
where
    F: FnOnce(Option<(String, Vec<u8>)>) + 'static,
{
    pick_file_async("Todos los archivos", &["*"], on_loaded);
}

#[cfg(target_arch = "wasm32")]
pub fn pick_file_async<F>(_filter_name: &'static str, extensions: &'static [&'static str], on_loaded: F)
where
    F: FnOnce(Option<(String, Vec<u8>)>) + 'static,
{
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::{JsCast, JsValue};

    let accept = extensions
        .iter()
        .map(|ext| {
            if ext.starts_with('.') {
                ext.to_string()
            } else {
                format!(".{}", ext)
            }
        })
        .collect::<Vec<_>>()
        .join(",");

    let mut callback_slot = Some(on_loaded);
    let closure = Closure::once(move |name: String, u8_array: js_sys::Uint8Array| {
        if let Some(cb) = callback_slot.take() {
            let bytes = u8_array.to_vec();
            cb(Some((name, bytes)));
        }
    });

    let window = match web_sys::window() {
        Some(w) => w,
        None => return,
    };

    // Inyección de seguridad por si no estuviese en el HTML
    let _ = js_sys::eval(r#"
        if (!window._signals_sdr_pick_file) {
            window._signals_sdr_pick_file = function(accept, callback) {
                const input = document.createElement('input');
                input.type = 'file';
                if (accept) input.accept = accept;
                input.style.display = 'none';
                input.onchange = function() {
                    if (!input.files || input.files.length === 0) return;
                    const file = input.files[0];
                    const reader = new FileReader();
                    reader.onload = function() {
                        const u8 = new Uint8Array(reader.result);
                        callback(file.name, u8);
                    };
                    reader.readAsArrayBuffer(file);
                };
                document.body.appendChild(input);
                input.click();
                setTimeout(() => { if (input.parentNode) input.parentNode.removeChild(input); }, 60000);
            };
        }
    "#);

    if let Ok(func) = js_sys::Reflect::get(&window, &JsValue::from_str("_signals_sdr_pick_file")) {
        if let Some(f) = func.dyn_ref::<js_sys::Function>() {
            let _ = f.call2(&window, &JsValue::from_str(&accept), closure.as_ref().unchecked_ref());
            closure.forget();
        }
    }
}

/// Guarda o descarga un archivo de forma transparente:
/// - En Desktop: Abre el diálogo nativo "Guardar como..." (rfd::FileDialog) para que el usuario elija ubicación y nombre.
/// - En Web: Dispara la descarga directa en el navegador.
pub fn save_or_download_file(
    default_filename: &str,
    filter_name: &str,
    extensions: &[&str],
    #[allow(unused_variables)] mime_type: &str,
    bytes: &[u8],
) -> Result<Option<std::path::PathBuf>, String> {
    #[cfg(target_arch = "wasm32")]
    {
        crate::web_utils::trigger_browser_download(default_filename, bytes, mime_type)
            .map_err(|e| format!("Error en descarga web: {:?}", e))?;
        Ok(None)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let dialog = rfd::FileDialog::new()
            .set_file_name(default_filename)
            .add_filter(filter_name, extensions);
        if let Some(path) = dialog.save_file() {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            std::fs::write(&path, bytes).map_err(|e| format!("Error al escribir archivo: {}", e))?;
            Ok(Some(path))
        } else {
            Ok(None) // Usuario canceló el diálogo
        }
    }
}
