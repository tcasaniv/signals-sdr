#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use signals_sdr::SignalsSdrApp;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result<()> {
    #[cfg(target_os = "windows")]
    attach_console_if_needed();

    init_app_logger();

    use signals_sdr::server::{parse_cli_args, print_help, print_version, run_server, CliMode};

    match parse_cli_args() {
        CliMode::Help => {
            print_help();
            return Ok(());
        }
        CliMode::Version => {
            print_version();
            return Ok(());
        }
        CliMode::Serve(config) => {
            if let Err(e) = run_server(config) {
                eprintln!("Error al ejecutar servidor web LAN: {}", e);
            }
            return Ok(());
        }
        CliMode::Desktop => {
            // Continúa a ejecutar la interfaz gráfica nativa de escritorio
        }
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1100.0, 780.0])
        .with_min_inner_size([380.0, 500.0])
        .with_title("Signals SDR - Generador Didáctico de Señales de Radio");

    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon_256.png")) {
        viewport = viewport.with_icon(icon);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "Signals SDR",
        native_options,
        Box::new(|cc| {
            egui_extras::install_image_loaders(&cc.egui_ctx);
            egui_icons::initialize(&cc.egui_ctx);
            Ok(Box::new(SignalsSdrApp::default()))
        }),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {
    // Para plataforma WebAssembly en localhost o servidor web
    use eframe::wasm_bindgen::JsCast as _;
    let web_options = eframe::WebOptions::default();

    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window()
            .expect("Sin ventana global")
            .document()
            .expect("Sin documento");

        let canvas = document
            .get_element_by_id("signals_sdr_canvas")
            .expect("No se encontró el elemento canvas signals_sdr_canvas")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("Elemento no es un Canvas");

        let runner = eframe::WebRunner::new();
        let start_result = runner
            .start(
                canvas,
                web_options,
                Box::new(|cc| {
                    egui_extras::install_image_loaders(&cc.egui_ctx);
                    egui_icons::initialize(&cc.egui_ctx);
                    Ok(Box::new(SignalsSdrApp::default()))
                }),
            )
            .await;

        if let Some(window) = web_sys::window() {
            match start_result {
                Ok(()) => {
                    if let Ok(ready_fn) = js_sys::Reflect::get(&window, &"_signals_sdr_ready".into()) {
                        if let Some(func) = ready_fn.dyn_ref::<js_sys::Function>() {
                            let _ = func.call0(&window);
                        }
                    }
                }
                Err(e) => {
                    let msg = format!("{e:?}");
                    if let Ok(err_fn) = js_sys::Reflect::get(&window, &"_signals_sdr_error".into()) {
                        if let Some(func) = err_fn.dyn_ref::<js_sys::Function>() {
                            let _ = func.call1(&window, &msg.into());
                        }
                    }
                }
            }
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
struct SignalsLogFilter<L> {
    inner: L,
}

#[cfg(not(target_arch = "wasm32"))]
impl<L: log::Log> log::Log for SignalsLogFilter<L> {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        self.inner.enabled(metadata)
    }

    fn log(&self, record: &log::Record) {
        // Filtrar advertencias benignas de enumeración SDRplay cuando el servicio no está corriendo
        if record.target() == "soapysdr" {
            let msg = format!("{}", record.args());
            if msg.contains("sdrplay_api") || msg.contains("sdrplay") {
                return;
            }
        }
        self.inner.log(record);
    }

    fn flush(&self) {
        self.inner.flush();
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn init_app_logger() {
    let inner = env_logger::Builder::from_default_env().build();
    let max_level = inner.filter();
    let filter = SignalsLogFilter { inner };
    let _ = log::set_boxed_logger(Box::new(filter));
    log::set_max_level(max_level);
}

#[cfg(all(not(target_arch = "wasm32"), target_os = "windows"))]
fn attach_console_if_needed() {
    extern "system" {
        fn AttachConsole(dwProcessId: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = 0xFFFFFFFF;
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}
