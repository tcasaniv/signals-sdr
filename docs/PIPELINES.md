# Guía de Pipelines Didácticos (Signals SDR v0.5.0)

Cada pipeline en **Signals SDR** está estructurado en **4 pasos pedagógicos transparentes** para evitar el efecto "caja negra":

1. **Elegir fuente:** Carga de imágenes (`PNG`, `JPG`, `BMP`, `WebP`), audio (`WAV`, `MP3`), texto/datos binarios o archivos I/Q.
2. **Codificar / Modular:** Desglose por fases con vistas previas intermedias, visualizadores (`Osciloscopio I/Q` y `Espectrograma / Cascada RF` colapsados por defecto) y micro-pistas teóricas en vivo.
3. **Efectos de canal:** Simulación física en segundo plano (multi-hilo con `std::thread::scope` para señales largas) de AWGN, Doppler orbital, desvanecimiento Rayleigh/Rician, atenuación FSPL, imperfecciones I/Q y *Noise Padding*.
4. **Transmisión:** Hardware SDR (`HackRF`, `SoapySDR`), servidor `RTL-TCP`, streaming `GNU Radio` (TCP/UDP) o exportación I/Q normalizada.

---

## Catálogo de Pipelines

| Categoría | Pipeline | Frecuencia / Banda | Características Clave |
| :--- | :--- | :--- | :--- |
| **Satélites** | **NOAA APT** | `137.1 MHz` | Preprocesamiento Canales A/B (909 px), trama matricial 2080 px, subportadora AM 2400 Hz, modulación FM 17 kHz. |
| **Satélites** | **METEOR LRPT** | `137.9 MHz` | Compresión JPEG MCU (8x8), protocolo CCSDS + FEC (Reed-Solomon + Convolucional), OQPSK 72 ksps + RRC. |
| **SSTV** | **ISS SSTV** | `145.8 MHz` | Protocolo ARISS (`Robot 36`, `PD 120`, `Martin 1`), preprocesamiento y vista previa/descarga en Fase 1, audio 48 kHz y FM RF. |
| **SSTV** | **Generic SSTV** | `HF / VHF` | Multiprotocolo (`Martin`, `Scottie`, `Robot`, `PD`, `BW`), preprocesamiento exacto por modo con vista previa y descarga PNG. |
| **Analógicas** | **Generic FM** | `88–108 MHz` | Presets WFM/NFM/PMR446/NOAA, pre-énfasis (50/75 µs) y cálculo en vivo de **Ancho de Banda de Carson** e índice $\beta$. |
| **Analógicas** | **Generic AM** | `HF / Airband` | `DSB-FC`, `DSB-SC`, `SSB USB/LSB` (Hilbert), control de índice $m$ con eficiencia útil $\eta$ y alerta de sobremodulación ($m > 1.0$). |
| **Digitales** | **Modulación Digital** | `433.9 MHz` | Fuente por DIP Switch 8-bit, texto ASCII o forma sintética; `OOK`, `4-ASK`, `2/4-FSK`, `BPSK`, `QPSK`, filtro RRC/RC, constelación y tasa `bps`/BW. |
| **Digitales** | **Código Morse (CW)** | `7.030 MHz` | Traducción ITU, sidetone 48 kHz con rampa coseno alzado anti-clicks, temporización **PARIS** en ms, envolvente CW y espectrograma RF. |
| **Instrumentos** | **Generador de Señales** | `VHF / RF` | Ondas sintéticas (senoidal, cuadrada, triangular, sierra, barrido Chirp, ruido AWGN/uniforme) con desplazamiento IF y visualizadores I/Q. |
| **I/Q DSP** | **Generic IQ** | `Banda Base` | Carga e inspección de archivos I/Q (`.wav`, `.raw`, `.cu8`, `.sc16q11`, `.sigmf`), filtros, remuestreo y corrección de balance I/Q. |
