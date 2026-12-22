# Signals SDR

[![Licencia: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](LICENSE)
[![Versión](https://img.shields.io/badge/version-0.6.0-green.svg)](Cargo.toml)
[![Rust: 2021](https://img.shields.io/badge/Rust-2021_Edition-orange.svg)](https://www.rust-lang.org/)
[![UI: Material 3 / HIG](https://img.shields.io/badge/UI-Material_3_%2F_Apple_HIG-purple.svg)](docs/ARCHITECTURE.md)
[![Tests: 64 passed](https://img.shields.io/badge/tests-64%20passed-brightgreen.svg)](tests/)

**Signals SDR** es una suite gráfica multiplataforma en Rust (`egui` / `eframe`) para generación, modulación, simulación física de canal y transmisión de señales de radiofrecuencia (RF) y satelitales en tiempo real.

Diseñada para **estudiantes universitarios, docentes, radioaficionados e investigadores**, convierte cada transmisión en un flujo didáctico transparente de 4 pasos (Fuente $\rightarrow$ Codificación/Modulación $\rightarrow$ Efectos de Canal $\rightarrow$ Transmisión).

---

## Características Clave

- **10 Pipelines Didácticos:** Satélites (`NOAA APT`, `METEOR LRPT`), SSTV (`ISS SSTV`, `Generic SSTV` con preprocesamiento y vista previa), Analógicas (`Generic FM`, `Generic AM`), Digitales (`Modulación Digital`, `Código Morse CW`), Instrumentos (`Generador de Señales`) y `Generic IQ`.
- **Instrumento Virtual de Laboratorio + Red SDR:** Espectro FFT, Cascada temporal, Osciloscopio I/Q, Constelación OQPSK/QAM y Diagrama de Ojo (`signal-instrument`); servidor RTL-TCP y streaming GNU Radio UDP/TCP (`sdr-network`); hardware SDR vía `seify` / `SoapySDR`.
- **UI/UX Adaptativa y 11 Temas:** Diseño responsivo (Escritorio $\ge 720\text{ px}$ / Móvil $< 720\text{ px}$), iconografía vectorial (`egui_icons`) y 11 temas claros/oscuros con contraste unificado.
- **Rendimiento y Multiplataforma:** Efectos de canal paralelos (`rf-channels`), compilación `--release` optimizada (`Thin LTO`, `strip`, `panic = "abort"`), empaquetado **AppImage** en Linux, soporte para Windows, Linux, macOS Apple Silicon, Raspberry Pi (ARM) y WebAssembly.

---

## Documentación Detallada

- **[Guía de Pipelines Didácticos (`docs/PIPELINES.md`)](docs/PIPELINES.md)** — Detalle de los 10 pipelines, fases, preprocesamiento y micro-pistas teóricas.
- **[Instrumento Virtual y Servidor RTL-TCP (`docs/VIRTUAL_INSTRUMENTS.md`)](docs/VIRTUAL_INSTRUMENTS.md)** — VSA integrado, constelación, cascada y emulación RTL-SDR.
- **[Arquitectura del Sistema (`docs/ARCHITECTURE.md`)](docs/ARCHITECTURE.md)** — Diseño modular, crates externos y flujo de datos.
- **[Roadmap (`ROADMAP.md`)](ROADMAP.md)** — Estado actual (`v0.6.0`) y próximos hitos.
- **[Registro de Cambios (`CHANGELOG.md`)](CHANGELOG.md)** — Historial de versiones.

---

## Compilación y Ejecución Rápida

```bash
# Ejecutar en modo optimizado (Windows, Linux, macOS, Raspberry Pi)
cargo run --release

# Ejecutar suite completa de pruebas (64 tests)
cargo test
```

> Para dependencias de compilación y configuración por plataforma (Windows, Linux, macOS Apple Silicon y WebAssembly), consulta [docs/BUILDING.md](docs/BUILDING.md) o [CONTRIBUTING.md](CONTRIBUTING.md).

---

## Licencia

Distribuido bajo licencia **GPL-3.0-or-later**. Consulta [LICENSE](LICENSE) para más detalles.
