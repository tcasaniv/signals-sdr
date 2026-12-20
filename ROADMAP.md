# Signals SDR: Roadmap y Plan de Desarrollo

> **Documento de referencia para desarrolladores, colaboradores y agentes de Inteligencia Artificial.**
> Define la arquitectura, el estado de implementación actual (**v0.5.0**) y las fases de desarrollo hacia la automatización CLI (`signals-sdr-cli`), nuevos protocolos y la futura suite bidireccional Transmisor/Receptor.

---

## 1. Misión y Visión Educativa y de Investigación

**Signals SDR** es una suite de generación, modulación, acondicionamiento y transmisión de señales de radiofrecuencia (RF) y satelitales, diseñada para servir como plataforma de entrenamiento, laboratorio interactivo y docencia e investigación en universidades, institutos técnicos y comunidades de radioaficionados y telecomunicaciones.

### El Problema
Tradicionalmente, quienes aprenden y desarrollan en radio definida por software (SDR), telecomunicaciones aeroespaciales o procesamiento digital de señales (DSP) dependen de:
1. El paso impredecible de satélites meteorológicos sobre su horizonte (con pocas pasadas al día y duración limitada de 10 a 15 minutos).
2. Equipos de recepción al aire libre expuestos al clima, interferencias locales y problemas de antena.
3. Dificultad para reproducir casos de estudio con condiciones controladas de ruido, desvanecimiento o Doppler.
4. Elevado costo de instrumentos de laboratorio físicos (osciloscopios de RF con trigger en cuadratura, analizadores vectoriales de señales VSA y generadores de señales vectoriales VSG).

### La Solución de Signals SDR
Signals SDR invierte el flujo: permite **generar transmisiones idénticas a las señales reales emitidas por satélites y transmisores analógicos y digitales**, acondicionarlas con degradaciones de canal reales (AWGN, Doppler, Fading), exportarlas en múltiples formatos I/Q (`.wav`, `.sc16q11`, `.raw`, etc.) o transmitirlas por cable/antena a baja potencia con hardware SDR (HackRF, bladeRF, USRP) o a través de la red local mediante RTL-TCP o streaming UDP. Además, incorpora instrumentos virtuales de instrumentación rigurosa (osciloscopio con trigger calibrado, VSA con sincronismo de símbolo y apertura de ojo).

---

## 2. Estado de Implementación (v0.5.0 / v0.6.0 en desarrollo)

### 2.0. Organización Modular por Función
- **Visualización e instrumentación:** `signal-instrument` (espectro, cascada, osciloscopio, ojo, constelación, espectrograma, tema y paletas).
- **Red SDR:** `sdr-network` (servidor RTL-TCP con *deadline monotónico* y streaming GNU Radio UDP/TCP).
- **Efectos de canal RF:** `rf-channels` (AWGN, Doppler, fading y presets).
- **Archivos I/Q:** `iq-files` (importación/exportación WAV, SC16, int8 y float32).
- **Codificación y modulación:** `apt-encoder`, `lrpt-encoder`, `sstv-encoder`, `fm-modulator`, `am-modulator`, `cw-modulator`, `ask-modulator`, `fsk-modulator`, `psk-modulator`, `signal-generator`.

### 2.1. Arquitectura de UI/UX Unificada (Material 3 + Apple HIG)
- **Framework:** `egui / eframe` en Rust puro a 60 FPS estables.
- **Diseño Adaptativo y Responsivo:**
  - Breakpoint dinámico en **720 px de ancho**.
  - **Modo Escritorio ($\ge$ 720 px):**
    - Navigation Rail lateral estrecho (72 px) con píldoras de selección M3 e interruptor de tema visual.
    - Panel de catálogo deslizable y redimensionable libremente por el usuario (220 px a 450 px) con sincronización activa de arrastre y chip wrapping dinámico sin rebote.
    - Barra de búsqueda instantánea Material 3 con botón de borrado `✕` dinámico delimitado.
    - Chips de filtrado rápido con desplazamiento horizontal (`Todos`, `Satélites`, `SSTV`, `Analógicas`, `I/Q DSP`).
    - Panel secundario de Ajustes con tarjetas interactivas a ancho completo (`ui.available_width()`), bordes redondeados M3 (10 px) e iconos vectoriales de chevron derecho.
  - **Modo Móvil ($<$ 720 px):**
    - Barra superior táctil con botón de retorno asistido en flujo *Master-Detail*.
    - Barra inferior de navegación con indicadores de píldora M3 e iconos vectoriales.
    - **Sub-barras Atómicas Contextuales:** Organización de opciones secundarias en filas semánticas independientes para pantallas estrechas (< 620 px), eliminando quiebres verticales de texto.
    - **Barra de Reproducción en 3 Niveles:** Adaptación específica en 3 niveles de ancho (< 480 px, 480 a 820 px, $\ge$ 820 px) con slider de scrubbing a ancho completo y tiempo compacto `mm:ss / mm:ss`.
- **Iconografía Vectorial:** Ausencia total de emojis en la interfaz gráfica. Uso exclusivo de **Google Material Symbols & Icons** (`egui_icons` y [`crate::icons`]).
- **Temas:** Sistema de **11 temas** claros y oscuros persistentes (`Signals Slate`, `Signals Crisp`, `CRT Phosphor Green`, `Amber Radar`, `Solarized`, `Nord`, etc.) con contraste unificado y selección accesible.
- **Preprocesamiento y Visualizadores Uniformes:** Preprocesamiento con vista previa/descarga en Fase 1 de `NOAA APT`, `Generic SSTV` e `ISS SSTV`; `Osciloscopio I/Q` y `Espectrograma RF` colapsados en los 10 pipelines, y micro-pistas teóricas en vivo.
- **Rendimiento y Multiplataforma:** Efectos de canal paralelos multi-hilo (`std::thread::scope`), reutilización de buffer FFT en VSA, perfil `--release` optimizado (`Thin LTO`, `strip`, `panic = "abort"`), `Swatinem/rust-cache@v2` en CI/Release y dependencias SDR condicionales para preparar Android/iOS y Raspberry Pi.

### 2.2. Flujo Didáctico de 4 Subpestañas por Pipeline
Cada pipeline se divide transparentemente en 4 etapas pedagógicas:
1. **Subpestaña 1 (Elegir fuente):** Carga de imágenes locales, descarga por URL, audios WAV/MP3, DIP switches de 8 bits o archivos I/Q pregrabados.
2. **Subpestaña 2 (Codificar / Modular):** Explicación visual paso a paso de cada fase interna de procesamiento, preprocesamiento de imagen, síntesis de modulación con muestreo estroboscópico de decisión y suite de acondicionamiento digital I/Q.
3. **Subpestaña 3 (Efectos de canal):** Simulación de degradaciones de RF antes de la emisión.
4. **Subpestaña 4 (Transmisión):** Transmisión con hardware SDR, servidor RTL-TCP, streaming UDP GNU Radio o guardado en archivo I/Q.

### 2.3. Simulación de Canal y Ruido en Segundo Plano (Sin Truncamiento)
- **AWGN (Ruido Blanco Gaussiano Aditivo):** Control continuo de relación señal a ruido (SNR desde -10 dB hasta +40 dB) mediante generador pseudoaleatorio ultrarrápido y determinista (`FastRng`).
- **Desplazamiento Doppler:** Simulación del paso orbital del satélite con desviación temporal de portadora (modelo hiperbólico LEO $\pm 3\text{ kHz}$, deriva lineal y offset estático).
- **Fading y Atenuación:** Presets didácticos para simular desvanecimiento por multitrayecto (Rician / Rayleigh) y pérdidas de espacio libre (FSPL).
- **Cálculo en Hilo Secundario sin Truncamiento:** Procesamiento asíncrono sobre un hilo de fondo del sistema operativo (`std::thread::spawn`), garantizando la preservación 1:1 del 100% de las muestras de la señal (ej. 17.5M+ muestras) para la transmisión continua.

### 2.4. Servidor RTL-TCP Didáctico Integrado
- Emulación del dongle RTL2832U sobre TCP (`127.0.0.1:1234`) con cabecera `RTL0` y sintonizador R820T.
- Soporte para **SDR#**, **SDR++**, **GQRX**, **WebSDR** y **GNU Radio**.
- Decodificación robusta con framing acumulativo de los comandos de ganancia por índice `0x0D` (29 pasos de ganancia de 0.0 a 49.6 dB) y ganancia directa `0x04`.
- Modelo físico de dither continuo del ADC ($\sigma_{\text{adc}} = 0.014$) con piso de ruido constante a **~ -75 dBFS** (eliminando el espectro plano a -200 dBFS).
- 15 tasas de muestreo estándar (0.25 MSps a 3.2 MSps) y adaptación dinámica del reloj de pacing.

### 2.5. Instrumentación Virtual de Laboratorio y Rigor Físico
- Integrado directamente en el panel flexible derecho (`CentralPanel`) con botón de cierre `[X]` sin modales flotantes invasivos.
- **Espectro RF (FFT):** Visualización de magnitud en dB con ventana Hann configurable y retención de picos máximos (amarillo) y mínimos (magenta).
- **Cascada Espectral (Waterfall):** Representación bidimensional tiempo-frecuencia con gradientes de color dinámicos.
- **Osciloscopio Digital con Edge Trigger Profesional:**
  - Circuitos de disparo configurables: fuentes en fase $I(t)$, cuadratura $Q(t)$ o envolvente $|IQ|$.
  - Detección de flanco ascendente ($\nearrow$) y descendente ($\searrow$) con histeresis analógica del 3% para evitar falsos disparos por ruido.
  - Modos de adquisición: **Auto** (refresco libre si no hay flanco), **Normal** (actualización estricta por evento) y **Single** (congelamiento de disparo único re-armable).
  - Base de tiempo física calibrada ($\mu\text{s}/\text{div}$, $\text{ms}/\text{div}$) y línea de umbral interactiva arrastrable.
- **Analizador Vectorial de Señales (VSA) y Diagrama de Constelación I/Q:**
  - **Smart Sync de Símbolo:** Detección automática de la tasa de símbolos y muestras por símbolo (SPS) de pipelines nativos (ej. Meteor LRPT con 4 SPS, Digital Mod con 40 SPS), junto con sintonización continua por DragValue (1..=256) para exploración de archivos I/Q externos (MATLAB / Python / grabaciones SDR).
  - **Alineación OQPSK ($Q = T_s/2$):** Compensación automática de medio símbolo en la rama de cuadratura para colapsar constelaciones OQPSK a 4 cuadrantes estándar.
  - **Algoritmo Auto-Eye (Apertura de Ojo):** Búsqueda automática del instante de reloj óptimo dentro del símbolo para decimar y congelar la constelación sin aberraciones transitorias ni parpadeo a 60 FPS.
  - **Desrotación Continua de Portadora:** Control angular de $0^\circ \dots 360^\circ$ para alinear la constelación.
  - **Normas de Potencia RF vs Grilla:** Conmutación entre norma física unitaria ($E_s=1.0$) y cuadrícula simbólica teórica ($\pm 1.0$).
  - **Guía Pedagógica:** Aclaración explícita para modulaciones analógicas continuas (FM, AM, SSTV, APT) con envolvente $|s|=1.0$.
- **Telemetría y Métricas:** Cálculo en vivo de potencia pico (dBFS), RMS, factor de cresta (PAPR), desbalance DC y aislamiento de portadora.
- **Exportación de Laboratorio en Alta Resolución (1080p PNG):** Guardado directo de gráficos anotados con encabezado institucional, parámetros de RF y configuración activa.

### 2.6. Suite Completa de Pipelines (Transmisión y Modulación)
1. **Modulación Digital (ASK / FSK / PSK):** Modulaciones digitales OOK, 4-ASK, 2-FSK, 4-FSK, BPSK y QPSK con conformación de pulsos RRC (filtro coseno alzado) y DIP switches interactivos.
2. **Código Morse CW:** Generador de telegrafía Morse internacional (ITU) con control de WPM, conformación de envolvente coseno alzado anti-clicks y síntesis CW/MCW.
3. **Generador de Señales Sintéticas:** Generador de formas de onda (seno, cuadrada con ciclo de trabajo ajustable, triangular, sierra) en audio e I/Q para calibración de laboratorio.
4. **NOAA APT (Automatic Picture Transmission):** 137.100 / 137.9125 MHz, trama APT analógica (2080 px/línea), subportadora AM 2400 Hz, modulación FM 17 kHz.
5. **METEOR LRPT (Low Rate Picture Transmission):** 137.100 / 137.900 MHz, JPEG DCT $8\times 8$, paquetes CCSDS Space Packet y VCDU, Reed-Solomon (255,223), Scrambler, Convolucional FEC ($k=7, r=1/2$), modulación digital OQPSK a 72 ksps.
6. **ISS SSTV (Estación Espacial Internacional):** 145.800 MHz FM estrecha, modos Robot 36, PD 120 y Martin 1.
7. **Generic SSTV (Multiprotocolo):** 11 modos de radioaficionados (Martin 1/2, Scottie 1/2/DX, Robot 36/72, PD 120/180/290, BW 8/12).
8. **Generic FM (Frecuencia Modulada):** Presets WFM (75 kHz), NFM (5 kHz), APT (17 kHz), pre-énfasis seleccionable (50 µs / 75 µs / plano) y offset IF.
9. **Generic AM (Amplitud Modulada):** DSB-FC (con índice $m$), DSB-SC, SSB USB y SSB LSB mediante transformada analítica de Hilbert.
10. **Generic I/Q (Gestor y Acondicionador I/Q):** Carga de archivos pregrabados, suite de acondicionamiento Paso 2 (filtro FIR pasa-bajos Hann, corrección de desbalance/ortogonalidad Gram-Schmidt, inversión espectral, AGC, squelch) y bypass didáctico.
11. **NOAA HRPT Didáctico:** Banda L (1.7 GHz) con modulación digital BPSK Split-Phase-L (Manchester) a 665.4 kbps.

### 2.7. Destinos de Emisión y Formatos I/Q
- **Hardware SDR:** Selector jerárquico de 2 etapas con Seify (HackRF, bladeRF, USRP, SoapySDR, Dummy).
- **Portabilidad Windows con Delay-Loading:** Ejecución inmediata sin dependencias estáticas de SoapySDR y autodetección en tiempo de ejecución de Radioconda, PothosSDR y Conda.
- **Streaming GNU Radio UDP:** Envío de paquetes I/Q en formatos `Float32`, `Complex32` e `Int16`.
- **Formatos de Archivo I/Q:** WAV I/Q PCM 16 bits estéreo, RAW SC16_Q11 (bladeRF-cli), RAW SC16 completo, RAW int8 (hackrf_transfer), RAW float32 (GNU Radio / inspectrum) y WAV Audio Mono.
- **Suite de Pruebas:** 42 pruebas automatizadas unitarias, de exportación, de trigger de osciloscopio y de pipelines pasando al 100%.

---

## 3. Próximas Fases de Desarrollo

### Fase 4: Automatización Headless y CLI Dedicado (`signals-sdr-cli`) (v0.6.0 - Prioritaria)
Permitirá la ejecución automatizada, procesamiento por lotes, control por SSH y evaluación por agentes de IA multimodales sin depender de interfaces gráficas ni capturas de pantalla manuales.
1. **Binario Independiente `signals-sdr-cli`:**
   - Binario complementario ligero en el mismo repositorio Workspace de Cargo, reutilizando la lógica interna de la librería (`signals_sdr`).
   - Interfaz en línea de comandos estructurada con `clap`:
     ```bash
     signals-sdr-cli run --pipeline meteor_lrpt --input foto.jpg --out-iq senal.sc16q11 --render-constellation constelacion.png --time-instant 1.25s
     ```
2. **Soporte Completo de Capacidades Sin UI (Feature Parity Total):**
   - Exportación de archivos I/Q en todos los formatos soportados (`.wav`, `.sc16q11`, `.int8`, `.raw32`).
   - Renderizado sin ventana (Headless rasterization) de gráficos de alta fidelidad: Espectro FFT, Cascada (Waterfall), Oscilograma temporal y Constelación I/Q.
   - Captura tanto del flujo acumulado completo como de un instante temporal exacto (equivalente al botón de "Pausa" e inspección estroboscópica de la UI).
3. **Estrategia de Validación con Demoduladores y Agentes de IA:**
   - Pruebas de integración de lazo cerrado (loopback tests) evaluando señales generadas contra demoduladores de referencia externos (ej. herramientas de SatDump / GNU Radio / decodificadores estándar) para evitar sesgos de confirmación cruzada.
   - Evaluación multimodal de constelaciones y espectros por agentes de IA para certificación de calidad antes de lanzamientos.

### Fase 5: Protocolos Satelitales y de Telemetría Avanzados (v0.7.0)
1. **NOAA HRPT Completo:** Flujo de tramas Minor Frame / Major Frame con telemetría AVHRR de 5 canales espectrales en tiempo real.
2. **GOES LRIT / HRIT:** Transmisión digital de satélites meteorológicos geoestacionarios con tramas CCSDS y modulación QPSK.
3. **APRS (Automatic Packet Reporting System):** Generador de paquetes AX.25 modulados en Bell 202 AFSK (1200 baudios) en 144.390 / 144.800 MHz.
4. **Inmarsat AERO / STD-C:** Señales de comunicaciones marítimas y aeronáuticas en banda L (~1.5 GHz).
5. **LoRa CSS (Chirp Spread Spectrum):** Modulación de espectro ensanchado para telemetría de picosatélites (PocketQube / CubeSat).

### Fase 6: Suite Bidireccional Todo-en-Uno TX / RX (v1.0.0)
Transformación de Signals SDR en una suite integral de telecomunicaciones que aúna generación/modulación y recepción/demodulación en una sola plataforma:
1. **Pipelines de Receptores / Decodificadores Integrados:**
   - Pipelines gemelos de recepción para demodular en tiempo real señales de audio y RF (SDR Rx, archivos I/Q o red RTL-TCP/UDP).
   - Demoduladores de referencia para NOAA APT, Meteor LRPT, SSTV, BPSK/QPSK, FSK y Morse CW.
2. **Operación Dual Simultánea (TX y RX en Red Local):**
   - Capacidad de ejecutar dos instancias independientes de Signals SDR (una en modo Transmisor y otra en modo Receptor) en el mismo equipo o en dos máquinas en red de laboratorio, permitiendo prácticas de telecomunicaciones completas sin hardware costoso.
3. **Protocolo y Servidor MCP (Model Context Protocol):**
   - Control y orquestación integral de la suite por agentes de Inteligencia Artificial para experimentación y docencia autónoma.

---

## 4. Guía para Nuevos Desarrolladores y Agentes de IA

1. **Documentación con Rustdoc:** Ejecute `cargo doc --no-deps --open` para explorar la referencia completa de la arquitectura y la API del crate.
2. **Convenciones de Código:** Mantener cero emojis en la interfaz de usuario; emplear exclusivamente [`crate::icons`] y `egui_icons`.
3. **Pruebas Continuas:** Cada nuevo modulador, instrumento o destino de transmisión debe incluir pruebas unitarias en `tests/` y mantener limpias las 42 pruebas existentes mediante `cargo test`.
4. **Versionado Semántico (SemVer):** Respetar estrictamente la convención SemVer (MAYOR.MENOR.PARCHE) para cada lanzamiento y mantener commits atómicos convencionales.
