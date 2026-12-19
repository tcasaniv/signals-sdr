# Changelog

Todos los cambios notables en este proyecto serán documentados en este archivo.

El formato se basa en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/)
y este proyecto se adhiere a [Semantic Versioning](https://semver.org/lang/es/).

---

## [0.6.0] - En desarrollo

### Refactorización y Arquitectura Modular (Crates Independientes en `crates.io`)
- **`signal-instrument v0.1.0` (`signal-instrument-rs`):** Extracción completa del Instrumento Virtual de Laboratorio (`virtual_sink.rs`, `spectrogram.rs`, `theme.rs`, paletas y `ThemeId`) a un crate independiente con soporte de widget embebible `egui`, núcleo DSP sin UI y aplicación `standalone` (`eframe` + `iq-files`). Incluye `export_title_prefix` configurable para las capturas PNG (establecido en `"SIGNALS SDR"` desde `src/ui/transmission.rs`). Eliminadas 9,241 líneas duplicadas de `signals-sdr`.
- **`sdr-network v0.1.2` (`sdr-network-rs`):** Extracción de `src/sdr/network_tx.rs` (servidor RTL-TCP y stream GNU Radio UDP/TCP) a un crate independiente sin dependencias obligatorias (`std::net`), modularizado en `controller.rs`, `gnuradio.rs` y `rtl_tcp.rs`, con **deadline monotónico** para eliminar *drift* acumulado y *underruns* en clientes como SDR++.
- **`rf-channels v0.1.0` (`rf-channels-rs`):** Extracción de la simulación de efectos de canal RF (`src/channel/effects.rs`, AWGN, Doppler, fading y presets) a un crate independiente en `crates.io`.
- **`iq-files v0.1.1`:** Eliminado el wrapper redundante `src/export/` (`formats.rs`, `mod.rs`) para consumir `iq-files` directamente en `signals-sdr` y sus tests.

### Corregido y Mejorado
- **Reproducción de Audio WAV (`rodio`):** Habilitada la feature `"wav"` en `Cargo.toml` y añadidos logs de advertencia en `src/ui/audio_player.rs` si falla la apertura o decodificación del audio.
- **Preprocesamiento en `ISS SSTV` (`Procesar Todo`):** `execute_pipeline` ahora ejecuta `step_preprocess` antes de codificar la trama SSTV para actualizar y mostrar la vista previa de Fase 1.
- **Guía de Compilación (`docs/BUILDING.md`):** Nueva guía unificada multiplataforma (Windows, Linux, macOS Apple Silicon y WebAssembly) enlazada desde `README.md`.
- **Controlador SoapySDR en Linux/Unix y Badges por SDR:**
  - Soporte nativo en `src/config.rs` y `src/app.rs` para detectar bibliotecas de SoapySDR (`libSoapySDR.so*`, `libSoapySDR.dylib`) en rutas estándar de **Fedora/RHEL/openSUSE** (`/usr/lib64`, `/usr/local/lib64`), **Ubuntu/Debian** (`/usr/lib/x86_64-linux-gnu`, `/usr/lib/aarch64-linux-gnu`, `/usr/lib`, `/usr/local/lib`) y entornos **Radioconda / Conda** (`~/radioconda/lib`, `/opt/radioconda/lib`, etc.).
  - Manejo multiplataforma de `PATH` (`std::env::split_paths` / `join_paths`) y configuración automática de `SOAPY_SDR_PLUGIN_PATH` en sistemas Unix.
  - Panel de **Diagnóstico de Módulos SoapySDR** en Ajustes que consulta `SoapySDRUtil --info` en tiempo real (filtrando rutas `(missing)`), muestra **badges visuales por cada SDR** con Material Icons (`egui_icons`) y avisa si no hay módulos instalados.
  - Validación estricta de rutas manuales en Linux (rechazando rutas de solo herramientas como `/usr/bin`), auto-escaneo al abrir la pestaña, fallback automático si una ruta guardada ya no existe, refresco automático al guardar/cambiar instalación y botón **"Restablecer automático"**.
- **Empaquetado Portable AppImage para Linux (`x86_64` / `aarch64`):**
  - Nuevo script `scripts/build-appimage.sh` junto a `packaging/linux/AppRun` y `packaging/linux/signals-sdr.desktop` con icono integrado (`assets/icon_256.png`).
  - Empaquetado automático de `libSoapySDR.so*`, módulos `SoapySDR/modules0.8/*.so` y sus dependencias SDR, además de `libasound.so.2`, `libxkbcommon.so.0` y `/usr/share/X11/xkb` para portabilidad entre distros.
  - Detección automática de la instalación integrada del AppImage (`APPDIR/usr/lib`) como `"AppImage - Integrado (Portable)"`.
  - Integración en `.github/workflows/release.yml` para generar y publicar el `.AppImage` en los releases de Linux.

---

## [0.5.0] - 2026-12-01

### Añadido y Mejorado (UI/UX, Pipelines y Rendimiento)
- **Preprocesamiento y Previsualización en Pipelines SSTV (`Generic SSTV` e `ISS SSTV`)**:
  - Botón `"1. Preprocesar imagen"` en la Fase 1 del Paso 2 con redimensionado exacto a la resolución nativa del modo elegido (y conversión monocromo en `BW 8`/`BW 12`), tarjeta `intermediate_preview_card` con vista previa, visor modal (`Ampliar`) y exportación PNG (`Descargar`).
- **Visualizadores y Micro-Pistas Didácticas sin Sobrecarga Visual**:
  - Acordeones colapsados de `Osciloscopio I/Q` y `Espectrograma / Cascada RF` añadidos en `Modulación Digital`, `Código Morse (CW)` y `Generador de Señales`, completando la uniformidad en los 10 pipelines.
  - Micro-pistas contextuales de 1 línea: eficiencia/sobremodulación en `Generic AM`, Regla de Carson ($\text{kHz}$ y $\beta$) en `Generic FM`, tasa `bps`/BW en `Modulación Digital` y temporización PARIS en `Código Morse CW`.
- **Armonización de Temas, Contraste y Diseño Responsivo**:
  - Corrección integral de `visuals.selection.stroke`, eliminación de `Color32::WHITE` hardcodeados, helpers `button_primary`/`button_secondary` y sliders responsivos en todos los pipelines.
- **Rendimiento, Tamaño Binario y CI/CD Multiplataforma**:
  - Procesamiento paralelo multi-hilo (`std::thread::scope`) en `src/channel/effects.rs` para señales largas ($\ge 250,000$ muestras) y reutilización de `fft_scratch` en `VirtualSink`.
  - Perfil `--release` optimizado (`lto = "thin"`, `codegen-units = 4`, `strip = true`, `panic = "abort"`), `rodio` sin codecs redundantes, `seify` condicional para móviles y `Swatinem/rust-cache@v2` en `.github/workflows/ci.yml` y `release.yml`.

### Añadido (Features)
- **Reproductor de Audio Sidetone en Pipeline de Código Morse (CW)**:
  - Generación acústica de alta pureza con envolvente coseno alzado anti-clicks configurable (WPM, tono en Hz y rampa en ms).
  - Empaquetado automático en formato WAV PCM mono de 16 bits a 48,000 Hz (`sidetone_morse_{freq}hz.wav`) persistido en disco y memoria.
  - Integración completa del componente `AudioPlayerWidget` con botones interactivos de Play/Pause, barra de búsqueda temporal elástica (*seek*), etiquetas de tiempo transcurrido y total, y botón para abrir en el reproductor multimedia predeterminado del sistema operativo.
  - Panel informativo con estadísticas del audio (tasa de muestreo, canales, cantidad de muestras y duración total en segundos) y oscilograma interactivo con zoom y exportación PNG.
  - Prueba unitaria automatizada `test_morse_cw_audio_generation_and_player`.
- **Cascada (Waterfall) Calibrada en Tiempo Real y Marcadores Dinámicos Móviles**:
  - **Calibración Temporal de Señal**: Corrección del avance de cascada desacoplando la medición de cuadros de interfaz (GPU) del tiempo físico de señal, eliminando la colisión del contador de tiempo.
  - **Sensibilidad a la Velocidad de Reproducción**: La tasa de desplazamiento de la cascada responde proporcionalmente a la velocidad seleccionada (`0.1x`, `0.25x`, `0.5x`, `1.0x`, `2.0x`, `5.0x`, `10.0x`), permitiendo inspección ultra-lenta o barridos acelerados.
  - **Marcadores de Tiempo Dinámicos Vinculados a la Señal**: Las líneas de retícula temporal (`0.5s`, `1.0s`, `2.0s`, `5.0s`, etc.) ya no son fijas en pantalla; nacen en la parte superior cuando la señal cruza cada múltiplo del intervalo y descienden físicamente junto a las tramas del espectro, con etiquetas legibles en el eje vertical (`MM:SS.s` o `SS.ss`).
  - **Detección Automática de Discontinuidades Temporales (*Seek*)**: Al desplazar manualmente el cursor en el slider temporal o pulsar el botón de reinicio, el sistema purga el historial desfasado y sincroniza de inmediato las marcas y tramas al nuevo instante de la señal.
- **Migración a `iq-files` v0.1.0 desde crates.io**:
  - Se actualiza la especificación de dependencias en `Cargo.toml` para consumir la versión oficial publicada en crates.io (`iq-files = "0.1.0"`), eliminando dependencias de rutas relativas locales.

- **Monorepo `iq-files`, Desacoplamiento DSP y Explorador Universal de Archivos I/Q**:
  - **Desacoplamiento Estricto de Formatos I/Q**: Se traslada toda la lógica DSP, codificación y decodificación de formatos I/Q al nuevo crate independiente `iq-files` v0.1.0 (ubicado en el monorepo `iq-files/rust`, publicable en `crates.io`).
  - **Monorepo Multilingüe `iq-files` (Rust, Python, MATLAB/GNU Octave)**:
    - Subcarpetas organizadas con funciones independientes que inician estrictamente con `load_` o `save_` (ej. `load_sc16q11.m`, `save_sc16q11.py`, `save_grcomplex.rs`), permitiendo copiar un solo archivo sin dependencias a la carpeta local del usuario.
    - Módulos unificadores (`iq_files.m`, `iq_files.py`, `lib.rs`) con su respectivo `README.md` y `CHANGELOG.md` en cada subcarpeta.
  - **Subpestañas de Origen en `GenericIqPipeline` (Paso 1: "1. Elegir fuente")**:
    - `Archivo I/Q`: Carga de archivos con selector universal, ficha técnica del formato (`IqFormat::short_name()`) y caché en memoria para re-interpretación en caliente al cambiar de formato sin reabrir el diálogo.
    - `Generar I/Q Sintético`: Generador integrado de portadoras y tonos complejos I/Q con frecuencia y duración configurables.
    - `Generar en software externo`: Guía interactiva para MATLAB/Octave, Python, GNU Radio (uso del bloque `File Sink`), Rust y comandos CLI de hardware SDR, con enlaces directos a las subcarpetas del monorepo en GitHub.
  - **Orientación para Cargar en Software Externo en Paso 4 (Exportación I/Q)**:
    - Guía de importación para MATLAB, Python, GNU Radio (bloque `File Source`) y Rust adaptada al formato de exportación seleccionado.
  - **Explorador Universal de Archivos (`pick_file_with_filters_async`)**:
    - Filtro predeterminado `Todos los archivos (*.*)` para abrir cualquier archivo con o sin extensión (`.sc16q11`, `.sigmf-data`, `.gr`, `.data`, `.grcomplex`, `.iq`, `.biniq`).
    - Filtro combinado de formatos I/Q y WAV, y filtros específicos por formato.
- **Duración Configurable en Modulaciones Digitales (`DigitalModPipeline`)**:
  - Control deslizante interactivo de duración objetivo (`target_duration_secs`) de 0.5 s a 30.0 s (por defecto 3.0 s) integrado en todas las fuentes de datos.
  - En **DIP Switch (8 bits)**: se añade control conjunto de duración y factor de repetición (`repeat_count`), con desglose en tiempo real de bits totales a modular y duración resultante en segundos.
  - En **Texto ASCII**: cálculo de bits requeridos (`needed_bits = baud_rate * duration * bits_per_symbol`) y concatenación cíclica del búfer de texto para garantizar señales digitales continuas de varios segundos.
  - En **Onda Sintética**: generación precisa de señales complejas sostenidas para esquemas BPSK, QPSK, ASK (2 y 4 niveles) y FSK (2 y 4 tonos).
  - Cálculo estricto de bits por símbolo según constelación para evitar sub-dimensionamiento en constelaciones multinivel (ej. QPSK / 4-ASK / 4-FSK con 2 bits/símbolo).
- **Generador de Tonos de Prueba Personalizado en AM y FM Genérico (`GenericAmPipeline` y `GenericFmPipeline`)**:
  - Selector de frecuencia de tono ajustable entre 50 Hz y 15,000 Hz (pasos de 50 Hz, por defecto 1,000 Hz).
  - Selector de duración de tono ajustable entre 0.5 s y 30.0 s (pasos de 0.5 s, por defecto 3.0 s).
  - Tarjeta de configuración con diseño profesional e iconografía vectorial (`ICON_TUNE` de `egui_icons`), eliminando botones estáticos rígidos.
  - Generación de archivos WAV dedicados tanto en disco como en memoria (`tono_{freq}hz_am.wav` y `tono_{freq}hz_fm.wav`), sincronizados de inmediato con el reproductor de audio y el osciloscopio de forma de onda.
- **Sistema de Preset Óptimo Dinámico, Sincronización Automática de Reloj y Calibración Manual Desbloqueada**:
  - **Eliminación de Sobreescritura por Cuadro (No Overwrite)**:
    - Se encapsula la configuración óptima en la estructura `VsaSignalPreset` gestionada por `set_signal_preset`.
    - Se elimina la asignación incondicional de campos en cada frame del bucle de renderizado (30–60 FPS), permitiendo que el usuario modifique libremente el tipo de filtro, roll-off $\alpha$, Costas PLL, OQPSK de-offset y SPS en el instrumento virtual sin que sus ajustes sean revertidos.
  - **Sincronización Inteligente Bidireccional con Paso 2 ("2. Codificar" / "2. Modular")**:
    - Cualquier modificación de parámetros en el paso 2 del pipeline (baudios, SPS, filtro conformador RRC/Half-Sine/Rectangular o factor de caída $\alpha$) actualiza automáticamente el instrumento virtual en tiempo real mientras el modo preset se encuentre activo.
    - Si el usuario modifica manualmente un parámetro dentro del instrumento virtual, el sistema conmuta automáticamente a **Modo Manual** (`preset_sync_enabled = false`), preservando intacta la calibración personalizada del usuario.
  - **Auto-Sincronización Inicial de Reloj (Symbol Timing Recovery)**:
    - Al abrir el instrumento o cargar una señal conocida, el algoritmo estroboscópico de fase óptima `find_best_eye_phase` se ejecuta automáticamente sin necesidad de intervención manual del usuario, abriendo la constelación centrada y el diagrama de ojo nítidamente abierto desde el primer instante.
  - **Botón Dual de Preset y Reversión en Barra de Reproducción**:
    - Ubicado estratégicamente junto al botón `Guardar PNG` con iconografía 100% vectorial de `egui_icons`:
      - **Activo**: `Preset Óptimo` (`ICON_AUTO_AWESOME`), estilo píldora azul activa indicando sincronización con el pipeline; al pulsarlo desbloquea la edición manual.
      - **Manual / Modificado**: `Revertir Preset` (`ICON_SETTINGS_BACKUP_RESTORE`), estilo neutral; al pulsarlo revierte inmediatamente todos los ajustes a los valores óptimos del pipeline y re-ejecuta la auto-sincronización de reloj.
    - En **Generic I/Q**, al tratarse de una señal desconocida, opera en modo 100% manual sin imponer preset ni mostrar el botón.
- **Suite VSA de Análisis Vectorial Digital, Filtro Adaptado y Recuperación de Portadora**:
  - **Filtro Adaptado Multitipo (Matched Filter)**:
    - Implementación de motor de convolución FIR con soporte de conformación de pulsos para:
      - *Root Raised Cosine (RRC)* con roll-off $\alpha$ configurable (0.05 a 1.0) y span de símbolos.
      - *Raised Cosine (RC Nyquist)* para verificación de respuesta en canal con ISI nula.
      - *Half-Sine (MSK)* para modulaciones de fase continua con envolvente constante.
      - *Rectangular (Integrate & Dump)* para análisis elemental paso bajo.
      - *Bypass / None* para visualización de pulsos impulsivos directos.
  - **Sincronización de Reloj (Symbol Timing Recovery)**:
    - Algoritmo de estimación de fase óptima de muestreo de símbolo $\tau \in [0, \text{SPS}-1]$ maximizando la apertura del ojo y la energía de decisión.
    - Compensación de retardo de medio símbolo ($T_s / 2$) para cuadratura en OQPSK (Meteor LRPT).
  - **Sincronización de Portadora (Bucle de Costas / PLL de 2º Orden)**:
    - Bucle PLL con detector de error de fase para BPSK y QPSK con ancho de banda de bucle y amortiguamiento óptimo ($\zeta = 0.707$).
    - Estimación y desgiro automático de corrimiento Doppler y deriva de fase residual en tiempo real, bloqueando los puntos de la constelación en sus posiciones discretas en lugar de anillos continuos.
    - Indicador de estado de enganche (`PLL LOCK`) y readout de error de frecuencia estimada residual (Hz) con conmutador de activación instantánea.
- **Pestaña y Visualizador de Diagrama de Ojo (Eye Diagram)**:
  - Nueva pestaña dedicada `VirtualSinkTab::EyeDiagram` en el instrumento virtual de laboratorio.
  - Trazado de fósforo superpuesto multitraza (8 a 256 trazas configurables) con decaimiento de intensidad fosforescente.
  - Selección de intervalo temporal de barrido: 2 Periodos de Símbolo ($2 T_s$) o 3 Periodos ($3 T_s$).
  - Selección de canales: Canal I(t) en fase, Canal Q(t) en cuadratura o Ambos simultáneos.
  - Línea vertical indicadora del instante óptimo de decisión estroboscópica $\tau$.
  - Telemetría y métricas cuantitativas en vivo: *Eye Height* (Apertura vertical del ojo), *Eye Width* (Apertura temporal) y *Jitter / ISI* (Dispersión de cruce por cero).
  - Exportación PNG de alta resolución del diagrama de ojo con calibración de retícula y marcas de decisión.
- **Selector de Visibilidad de Pestañas Previo a la Apertura**:
  - Reemplazo del selector simple de pestaña inicial por una lista interactiva de verificación de visibilidad (`tab_*_visible`) en la tarjeta del sumidero virtual:
    - *Espectro RF*, *Cascada*, *Dominio del Tiempo*, *Diagrama de Ojo*, *Constelación I/Q*.
  - Desactivación automática por defecto de pestañas digitales (Diagrama de Ojo y Constelación I/Q) para pipelines analógicos (NOAA APT, FM Genérico, AM Genérico, ISS SSTV, SSTV Genérico, CW Morse y Generador de Señales), manteniendo la interfaz limpia y enfocada.
  - Activación completa de pestañas digitales para pipelines digitales (Meteor LRPT, NOAA HRPT, Modulación Digital y Generic I/Q).
  - Lógica de fallback transparente (`ensure_active_tab_valid`): si el usuario desmarca la pestaña actualmente activa, el instrumento conmuta de inmediato a la primera pestaña visible sin bloquearse ni mostrar un panel vacío.
- **Preconfiguración Automática en Pipelines y Múltiples Filtros en Modulador Digital**:
  - `DigitalModPipeline`: selector de filtro conformador (`PulseFilterType`) que permite alternar dinámicamente entre RRC, Raised Cosine, Half-Sine, Rectangular y Bypass con slider de roll-off $\alpha$.
  - Preconfiguraciones dedicadas para Meteor LRPT ($\alpha = 0.6$, OQPSK de-offset, 4 SPS), NOAA HRPT ($\alpha = 0.5$, 4 SPS) y modulación digital con bucle de Costas habilitado por defecto.
  - Generic I/Q preconfigurado como entorno de análisis manual completo estilo instrumental de laboratorio.
- **Modularización Semántica de Submenús VSA**:
  - Estructuración de opciones de análisis digital en submenús dedicados: *Filtro Adaptado y Roll-Off*, *Sincronización de Reloj*, *Sincronización de Portadora*, *Ajustes Constelación*, *Traza y Canales de Ojo*, y *Mediciones de Ojo*.
- **Modularización de Submenús en Cascada y Sincronización de Herramientas**:
  - **Submenús Profesionales Específicos y Compartidos**: Reestructuración del panel lateral para que la pestaña de Cascada (Waterfall) no agrupe opciones en un bloque único, sino en submenús modulares dedicados:
    - *Escala y Colormap dB*: Autoescala de color, límites dB Mín y dB Máx, resolución de columnas y profundidad de buffer con botón de limpieza de historia.
    - *Base de Tiempo y Retícula*: Eje vertical de tiempo, conmutador de retícula temporal y selector de intervalo en segundos y minutos (0.5s a 5 min), con diagnóstico de buffer en tiempo real.
    - *Frecuencia y FFT (Compartido)*: Control directo de Span (zoom 100%, 50%, 25%, 10%, 5%), desplazamiento de centro (offset Hz), bins FFT (512 a 16384) y ventanado matemático sin necesidad de alternar a la pestaña de Espectro. Al cambiar el tamaño de bins FFT, el buffer de historia se limpia automáticamente para preservar la coherencia espectral.
    - *Marcadores de Espectro (Compartido)*: Gestión completa de marcadores $M_1 \dots M_6$, búsqueda inteligente de picos y valles con parámetros de excursión y umbral, y conmutador para proyectar marcadores en la cascada.
  - **Retícula Temporal de Alto Contraste y Visibilidad Inmediata**:
    - Líneas horizontales discontinuas (dashed) de alto contraste (`rgba(255, 255, 255, 210)`) que contrastan sobre cualquier paleta de color.
    - Proyección dual: marcas precisas de tiempo acumulado cuando el buffer avanza, y líneas de referencia visual inmediata desde el primer segundo para evitar pantallas vacías o desprovistas de cuadrícula.
  - **Interacción Directa sobre el Lienzo de Cascada**:
    - Soporte completo de clic y arrastre (`click_and_drag`) sobre el espectrograma para trasladar o posicionar el marcador activo de frecuencia ($M_1 \dots M_6$) en tiempo real.
- **Suite Profesional de Cascada Espectral (Waterfall / Espectrograma)**:
  - **Ejes Calibrados de Tiempo y Frecuencia**:
    - Eje vertical izquierdo con marcas de tiempo transcurrido en segundos (`-0.0s`, `-1.0s`, `-2.0s`) o minutos (`-1.0m`, `-2.0m`).
    - Eje horizontal inferior con frecuencia calibrada en MHz / kHz.
  - **Líneas de Intervalo Temporal Configurables**:
    - Retícula horizontal sobre la cascada con intervalo seleccionable por el usuario (0.5 s, 1.0 s, 2.0 s, 5.0 s, 10.0 s, 30.0 s, 1.0 min, 2.0 min, 5.0 min).
  - **Sincronización de Span y Marcadores con Espectro RF**:
    - Opción para heredar el zoom (Span) y desviación de frecuencia del analizador de espectro, o ajuste independiente.
    - Proyección visual de los marcadores activos $M_1 \dots M_6$ superpuestos verticalmente en la cascada con distintivos identificadores de color.
  - **Autoescala Dinámica de Colores (Auto dB)**:
    - Botón de cálculo automático de límites `dB Mín` y `dB Máx` según percentiles reales del piso de ruido y picos de señal en memoria.
  - **Exportación PNG Enriquecida de Cascada**:
    - Capturas en PNG que incluyen marcas temporales, frecuencia calibrada, retícula y proyección de marcadores activos.
- **Iconografía 100% Vectorial con `egui_icons`**:
  - Reemplazo integral de emojis y flechas de texto crudo (`->`, `←`, `→`) en botones de navegación, transiciones de flujo y marcadores de laboratorio por iconos tipográficos vectoriales de Google Material Icons (`ICON_ARROW_FORWARD`, `ICON_ARROW_BACK`, `ICON_CHEVRON_LEFT`, `ICON_CHEVRON_RIGHT`, `ICON_AUTO_AWESOME`, `ICON_QUERY_STATS`, etc.).
- **Corrección de Geometría y Contraste en Instrumento Virtual**:
  - **Ajuste de Margen y Ancho del Drawer**: Cálculo estricto de padding y ancho máximo del panel lateral de ajustes para evitar cualquier desbordamiento o corte hacia el borde derecho de la pantalla.
  - **Leyendas y Badges Adaptativos**: El distintivo de norma ("RF" en constelación), la leyenda de canales del osciloscopio y el título de la cascada ahora emplean colores y superficies de alto contraste calibradas tanto para Modo Claro como Modo Oscuro.
- **Suite de Instrumentación de Laboratorio y Panel Flexible de Control**:
  - **Zoom Físico de Span Espectral y Desplazamiento en Tiempo Real**:
    - Mapeo físico exacto de los bins FFT hacia las coordenadas de pantalla interactiva y generador de capturas PNG con recorte estricto al rango de frecuencia visible $[f_{\text{start}}, f_{\text{end}}]$, logrando que reducir el Span (100%, 50%, 25%, 10%, 5%) expanda físicamente el trazado espectral y que el slider de desplazamiento central traslade la traza con suavidad en frecuencia.
  - **Filtro de Promedio Espectral (Trace Average / Video Filtering)**:
    - Acumulador exponencial de trazas en vivo con factor de profundidad configurable (2 a 64 trazas), estabilizando el piso de ruido y eliminando fluctuaciones visuales en señales rápidas.
  - **Búsqueda Avanzada de Picos y Valles con Excursión y Umbral (Peak & Min Search)**:
    - Navegación bidireccional inteligente: `Pico Global`, `← Pico` (Next Peak Left), `Pico →` (Next Peak Right), `Mínimo Global` (DANL / Notch Filter Dip), `← Mín` (Next Min Left) y `Mín →` (Next Min Right).
    - Incorporación de los parámetros de instrumentación profesional:
      - **Peak Excursion**: Descenso vertical mínimo en decibelios (dB) requerido a ambos lados de un pico para clasificarlo como máximo local válido, saltando fluctuaciones espurias del ruido.
      - **Peak Threshold**: Umbral absoluto en dBFS que descarta componentes que no superen el piso de ruido.
      - **Min Excursion**: Ascenso vertical mínimo en dB requerido a ambos lados para detectar valles reales en patrones de radiación y filtros muesca.
  - **Submenú Global de Exportación PNG Configurable (`PngExportSettings`)**:
    - Menú lateral dedicado para exportar imágenes con opciones globales (Tema visual: Auto, Forzar Claro, Forzar Oscuro; inclusión de encabezado/banner superior, cuadrícula y recuadro de telemetría de laboratorio).
    - Inclusión automática de marcadores activos $M_1 \dots M_6$ sobre la imagen exportada en PNG con líneas verticales discontinuas y banderas identificadoras.
    - Opciones específicas por instrumento: curvas Max Peak, Min Peak y Promedio en Espectro; cursores y leyenda en Osciloscopio; círculos y retícula en Constelación.
  - **Botón de Ajustes Compacto Responsivo (Material 3)**:
    - En anchos de cabecera estrechos (< 120 px o < 500 px de pantalla), el botón de ajustes se contrae automáticamente a un botón con icono (`ICON_SETTINGS`), evitando la deformación vertical de texto ("A \n j \n u \n s \n t \n e \n s").
  - **Banco de Marcadores con Distribución Auto-Wrap y Tabla al 100%**:
    - Disposición envuelta de los 6 botones de marcadores $M_1 \dots M_6$ para prevenir recortes en paneles angostos, con scroll horizontal y ancho total adaptativo en la tabla de mediciones.
  - **Contraste de Categorías en Modo Claro**:
    - Corrección de la paleta de chips inactivos en `AppTheme::Light` con superficie blanca sólida, borde definido (`#CBD5E1`) y texto de alto contraste (`#334155`), resolviendo el aspecto deslavado o invisible.
  - **Procesamiento Asíncrono por Fases en Segundo Plano y Retención de Pestaña**:
    - **Ejecución en Hilos Dedicados por Cada Fase Individual**: Cada fase del paso *"2. Codificar"* (y *"2. Modular"*) en **Meteor LRPT**, **NOAA APT**, **ISS SSTV** y **Generic SSTV** ahora se ejecuta en un hilo asíncrono (`std::thread::spawn` en desktop), evitando completamente que la aplicación se congele con el mensaje del sistema *"Signals SDR (No responde)"*.
    - **Indicadores Visuales en Vivo y Badges Responsivos**: El botón de la fase activa muestra un spinner dinámico (`ui.spinner()`) con mensaje descriptivo de carga, mientras que los acordeones correspondientes muestran la insignia de estado `[PROCESANDO]` en color azul/ámbar para informar al usuario de manera precisa el avance paso a paso.
    - **Renombrado a "Procesar Todo"**: Los botones de acción global en la cabecera del paso 2 fueron renombrados de *"Ejecutar Todo el Pipeline en un Clic"* / *"Ejecutar todo el Proceso"* a **"Procesar Todo"**, reflejando con exactitud que procesan integralmente la codificación y modulación de la señal sin iniciar la transmisión de RF física.
    - **Permanencia Didáctica en Pestaña 2 ("2. Codificar")**: Al finalizar "Procesar Todo", la aplicación permanece estrictamente en la pestaña *"2. Codificar"*, permitiendo al usuario inspeccionar con tranquilidad las métricas de canal, osciloscopios, espectrogramas generados y archivos exportados, y avanzar a *"3. Efectos de canal"* o *"4. Transmisión"* a su propio ritmo cuando lo decida.
  - **Panel de Ajustes con Scroll Vertical y Ficha Técnica Adaptativa**:
    - Integración de `egui::ScrollArea::vertical()` en el panel drawer lateral para evitar recortes de submenús en viewports de altura reducida.
    - La vista de *Ficha Técnica y Telemetría* se diseñó con tarjetas elásticas auto-adaptables (4 columnas en monitores amplios, 2 columnas en medianas y 1 columna en pantallas móviles compactas), garantizando que ningún parámetro de potencia, calidad, balance ni modulación se corte o desaparezca.
  - **Controles Avanzados de Espectro y FFT**:
    - **Control de Span y Desplazamiento de Frecuencia**: Selector de Span Ratio (5% a 100%) con desplazamiento de frecuencia central interactivo para zoom horizontal de alta resolución.
    - **Ventanas Matemáticas FFT**: Soporte para ventanado *Hann*, *Hamming*, *Blackman-Harris*, *Blackman*, *Flat-Top* y *Rectangular*.
    - **Conmutadores de Cuadrícula**: Toggles independientes para grilla en Espectro RF y Osciloscopio con colores de alto contraste ajustados a los estándares WCAG para tema claro y tema oscuro.
  - **Exportación PNG Consciente del Tema**:
    - Las capturas guardadas en PNG ahora respetan fielmente el tema visual activo del usuario (fondo técnico blanco limpio con cuadrícula gris clara para Tema Claro, y fondo técnico oscuro para Tema Oscuro).
  - **Lienzo al 100% y Purificación de Instrumentos Visuales**:
    - Eliminadas las barras de opciones horizontales amontonadas sobre las gráficas. El lienzo de la traza ocupa el 100% del ancho y aprovecha de forma óptima el espacio vertical.
    - Cuatro instrumentos visuales puros: *Espectro RF (FFT)*, *Cascada (Waterfall)*, *Dominio del Tiempo* y *Constelación I/Q*. La ficha técnica y telemetría de señal fue reubicada dentro del panel lateral de ajustes.
  - **Panel Lateral Flexible Derecho con Comportamiento Dual (Desktop / Mobile Overlay Drawer)**:
    - En pantallas amplias ($\ge 820\text{px}$), opera como panel flexible lateral derecho con navegación vertical jerárquica inspirada en equipos profesionales de laboratorio (Keysight, Rohde & Schwarz, Tektronix).
    - En pantallas compactas o dispositivos móviles (< $820\text{px}$), se despliega como un **Drawer Overlay** superpuesto sobre el instrumento con botón de retroceso (`[← Atrás]`) y botón de cierre (`[✕]`), eliminando desbordamientos verticales debajo de la gráfica.
  - **Barra de Mediciones en Vivo y Lecturas Numéricas Externas**:
    - **Live Measurement Bar** compacta y no invasiva directamente bajo el lienzo gráfico, con lecturas en tiempo real de $F_c$, $F_s$, Potencia Pico dBFS, Potencia RMS dBFS, PAPR dB y frecuencia del marcador principal $M_1$.
    - **Tabla de Marcadores de Espectro** estructurada en cuadrícula (`egui::Grid`) ubicada fuera del lienzo con indicación de $M_1 \dots M_6$, frecuencia, potencia absoluta dBFS, $\Delta f$ y $\Delta\text{dB}$.
    - **Lecturas de Cursores de Osciloscopio** numéricas fuera del lienzo para tiempo ($X_1, X_2, \Delta t, 1/\Delta t$) y voltaje ($Y_1, Y_2, \Delta V$).
  - **Exportación PNG de Laboratorio Estandarizada**:
    - Títulos y encabezados limpios sin redundancias ni etiquetas obsoletas (*"SIGNALS SDR - ESPECTRO DE FRECUENCIA RF"*, *"SIGNALS SDR - SEÑAL EN DOMINIO DEL TIEMPO (I/Q)"*, *"SIGNALS SDR - PLANO DE FASE Y CUADRATURA (I/Q)"*, *"SIGNALS SDR - ESPECTROGRAMA EN CASCADA (WATERFALL)"*).
  - **Osciloscopio con Autoset Inteligente**:
    - Cálculo automático de $V_{pp}$, ajuste de escala vertical al ~75% del margen dinámico, centrado de umbral de trigger en el nivel DC y calibración de base de tiempo a 3–5 periodos de la señal.
  - **Telemetría y Métricas Coherentes con Tooltips Didácticos Exhaustivos**:
    - Explicaciones pedagógicas en tooltips sobre potencia pico/RMS, PAPR, EVM, MER, SNR, OBW, SFDR, desbalance I/Q y offset DC.
  - **Escala de Espectro Extendida hasta +40 dBFS y sin Recortes Hardcodeados**:
    - Margen dinámico ampliado desde $-160\text{ dBFS}$ hasta $+40\text{ dBFS}$ con cálculo dinámico según el perfil de la señal transmitida.
  - **Smart Defaults Contextuales**: Al abrir el instrumento, se configuran automáticamente los parámetros idóneos según la naturaleza de la señal.
- **Suite de Modulaciones Digitales y Transmisión por Telegrafía (Nuevos Pipelines)**:
  - **Pipeline de Modulación Digital (ASK / FSK / PSK)**: Soporte completo de modulación digital OOK, 4-ASK, 2-FSK, 4-FSK, BPSK y QPSK. Incorpora DIP switches interactivos de 8 bits con visualización simultánea binaria/hexadecimal/ASCII, conformación de pulsos RRC (*Root-Raised Cosine*) con factor de caída $\alpha$ regulable y filtro de tramo de símbolos.
  - **Pipeline de Código Morse CW**: Generador de telegrafía Morse internacional (ITU) con velocidad ajustable en WPM, envolvente coseno alzado anti-clicks y síntesis en portadora pura CW y modulación MCW.
  - **Pipeline de Generador de Señales Sintéticas**: Síntesis de ondas de referencia (seno, cuadrada con duty cycle, triangular, rampa/diente de sierra) tanto en banda base I/Q como audio de calibración de laboratorio.
- **Osciloscopio Digital con Disparo (Edge Trigger) de Laboratorio Físico**:
  - Detección de flanco ascendente ($\nearrow$) y descendente ($\searrow$) con histeresis analógica del 3% para estabilizar y congelar formas de onda repetitivas sin deriva ni parpadeo a 60 FPS.
  - Modos de adquisición profesionales: **Auto** (refresco continuo libre), **Normal** (actualización condicionada a la ocurrencia de eventos de disparo) y **Single** (captura única congelada re-armable).
  - Fuentes de disparo seleccionables: En fase $I(t)$, Cuadratura $Q(t)$ y Magnitud Envolvente $|IQ|$.
  - Base de tiempo física calibrada con retícula de 10 divisiones horizontales ($\mu\text{s}/\text{div}$, $\text{ms}/\text{div}$) y línea de umbral de trigger interactiva arrastrable con indicación en tiempo real.
- **Smart Sync y Rigor VSA en Diagrama de Constelación I/Q**:
  - **Smart Sync de Símbolo**: Detección y enganche automático de tasa de símbolos y muestras por símbolo (SPS) en pipelines nativos (ej. Meteor LRPT 4 SPS, Digital Mod 40 SPS).
  - **Modo Exploración para Archivos I/Q Externos**: Selector continuo por `DragValue` (1 a 256 SPS) con presets rápidos (`[1, 2, 4, 8, 16, 32, 40, 64]`), permitiendo a investigadores analizar señales desconocidas importadas desde MATLAB, Python o receptores SDR hasta hacer colapsar los clusters de constelación.
  - **Guía Pedagógica para Señales Analógicas**: Indicación contextual clara para pipelines continuos (FM, AM, SSTV, APT) explicando la naturaleza de su envolvente circular constante ($|s|=1.0$).
  - **Muestreo Estroboscópico de Decisión**: Muestreo sintonizado en la fase óptima del ojo (`find_best_eye_phase`) en el paso 2 de modulación digital, eliminando trayectorias analógicas continuas sobremuestreadas y mostrando los atractores discretos reales de la constelación.

### Corregido (Fixes)
- **Restauración de Catálogo y Envoltura Fluida de Chips Material 3**:
  - Eliminado el ciclo de rebote infinito y redibujado que ocurría al estrechar el panel izquierdo en anchos intermedios.
  - Sustitución de `ui.horizontal_wrapped` descontrolado por diseño elástico que respeta los anchos límites sin oscilación geométrica.
- **Corrección de Bloqueo de Fase de Constelación a 60 FPS**:
  - Fijación del cursor muestreado a múltiplos enteros de SPS (`(cursor / sps) * sps`), impidiendo la modulación errática de fase entre cuadros.

---

## [0.4.5] - 2026-11-05

### Añadido (Features)
- **Suite VSA para Diagrama de Constelación I/Q en el Instrumento Virtual**:
  - **Modo Símbolos VSA**: Decimación a la tasa de símbolos con selección flexible de **SPS** (*Samples Per Symbol*: 1, 2, 4, 8, 16) para visualizar los puntos de decisión limpios en lugar de transiciones intermedias sobremuestreadas.
  - **Alineación OQPSK (De-offset Q)**: Retardo automático de $T_{\text{sym}} / 2 = \text{SPS} / 2$ muestras en el canal $Q$, colapsando instantáneamente la nube de OQPSK (ej. Meteor LRPT 72k) en 4 atractores nítidos de decisión.
  - **Sintonización de Fase de Ojo y Botón Auto-Ojo**: Ajuste micrométrico de la fase de muestreo ($0 \dots \text{SPS}-1$) con botón para centrar automáticamente la muestra en la máxima apertura del ojo.
  - **Desrotación Fina de Portadora**: Control angular continuo de $0^\circ \dots 360^\circ$ para alinear la orientación de constelaciones digitales (BPSK, QPSK, 8PSK, QAM).
  - **Normas de Escala RF vs Grilla Simbólica**:
    - *Norma de Potencia Unitaria RF ($E_s = 1.0$)*: Estándar de ingeniería de radiofrecuencia (CCSDS/SDR) con símbolos en $\pm 1/\sqrt{2}$ ($\pm 0.707$) sobre el círculo unitario $r=1.0$, aprovechando el 100% del rango dinámico del DAC sin saturación.
    - *Norma de Cuadrícula Simbólica ($\pm 1.0$)*: Normalizada por $\sqrt{2}$ para que los centros de decisión coincidan con las marcas cartesianas teóricas.
  - **Mediciones y Coordenadas Interactivas al Pasar el Cursor**: Cursor en cruz de alta precisión con cálculo matemático inverso del plano complejo: $I$, $Q$, magnitud de vector de símbolo $|s| = \sqrt{I^2 + Q^2}$, ángulo de fase $\theta = \operatorname{atan2}(Q, I)$ en grados, y nivel de señal relativo en decibelios ($20 \log_{10}|s|$ dBFS).
- **Exportación de Informes y Capturas de Laboratorio en Alta Resolución (PNG)**:
  - Exportación directa desde el Instrumento Virtual con renderizado anotado en resolución nativa 1920x1080.
  - Encabezado técnico institucional con metadatos del transmisor, frecuencia portadora central, tasa de muestreo y fecha/hora.
  - Parámetros de RF en vivo (SNR espectral, potencia de canal en dBFS, piso de ruido estimado) y configuración de constelación (Modo VSA, SPS, norma de potencia, rotación angular $\theta$).
- **Herramientas Avanzadas de Acondicionamiento y Limpieza I/Q (Paso 2 - Generic IQ)**:
  - **Filtro FIR Pasa-Bajos Simétrico (Denoising)**: Filtro de fase lineal con ventana de Hann y frecuencia de corte ajustable para suprimir ruido fuera de banda sin distorsionar la fase de los símbolos.
  - **Corrección Automática de Desbalance de Ganancia y Ortogonalidad I/Q**: Compensación de relación de amplitudes y ortogonalización Gram-Schmidt para eliminar imágenes espectrales y elipticidad.
  - **Inversión Espectral (Invert I/Q / Conjugate)**: Inversión de signo en el canal $Q$ para corregir grabaciones SDR con banda lateral invertida.
  - **Control Automático de Ganancia (AGC)**: Normalización inteligente de envolvente ante variaciones dinámicas de potencia.
  - **Supresor de Ruido / Squelch**: Umbral de corte configurable en dBFS.
  - **Bypass Automático y UI Didáctica**: Transparencia para señales sintéticas pre-generadas que no requieren acondicionamiento forzado.
- **Portabilidad Out-of-the-Box y Desacoplamiento de SoapySDR en Windows**:
  - **Delay-Loading (`/DELAYLOAD:SoapySDR.dll`)**: Eliminada la dependencia estática al inicio de Windows. La aplicación abre instantáneamente en cualquier equipo con Windows sin requerir instalaciones previas de Radioconda o PothosSDR ni arrojar la ventana *"No se encontró SoapySDR.dll"*.
  - **Auto-detección Dinámica y Registro en Tiempo de Ejecución**: Escaneo silencioso al arrancar en ubicaciones estándar (Radioconda, PothosSDR, Conda) y registro automático en el cargador dinámico de Windows con `SetDllDirectoryW` y `PATH`.
  - **Selector Manual de Entorno SoapySDR**: Banner intuitivo en la pestaña de Ajustes para alternar entre diferentes entornos instalados o forzar redetección con un clic.
  - **Scripts Asistentes de Soporte Multiplataforma**: Inclusión de `instalar-controladores-sdr.bat` en Windows y `instalar-dependencias.sh` en Linux/macOS dentro de los paquetes de distribución.

### Corregido (Fixes)
- **Diseño Responsivo Integral y Erradicación de Cortes Visuales en el Instrumento Virtual**:
  - **Sub-barras Atómicas Contextuales**: Eliminado el quiebre vertical de caracteres en `dB Máx:` (`d\nB\nM\ná\nx\n:`) en las pestañas de Espectro RF y Cascada mediante una distribución en 2 filas semánticas `ui.horizontal` explícitas para pantallas móviles (< 620 px).
  - **Prevención de Colisiones de Texto en Constelación I/Q**: En gráficos compactos (< 340 px), el distintivo superior izquierdo se sintetiza a `"RF"` (36 px) o `"Grilla"` (52 px) y la etiqueta del eje vertical se abrevia a `+Q`, manteniendo más de 65 px de margen libre y eliminando cualquier solapamiento.
  - **Sub-barra de Constelación Cohesiva**: Sliders y etiquetas (`Fase θ`, `Puntos`) agrupados de manera atómica sin saltos de línea desalineados.
  - **Barra de Reproducción en 3 Niveles Adaptativos**:
    - `< 480 px` (Móvil Ultra-compacto): Fila 1 de transporte y tiempo compacto (`mm:ss / mm:ss`, eliminando truncamiento); Fila 2 con barra de progreso a ancho completo; Fila 3 con velocidad, FFT y botón PNG.
    - `480 .. 820 px` (Tablet/Intermedio): 2 filas limpias con slider elástico.
    - `≥ 820 px` (Escritorio): Fila única balanceada.
  - **Altura Contenida del Gráfico (`plot_h`)**: Relación de aspecto acotada en móvil (máximo 260 px en espectro y 280 px en constelación) y reserva de margen vertical en escritorio, impidiendo que la barra de reproducción se sumerja o se oculte detrás de la barra de navegación.
- **Supresión de Spam en la Consola**: Supresión de advertencias espurias `sdrplay_api_Open() failed` cuando el servicio de Windows de SDRplay no se encuentra activo.

---

## [0.4.4] - 2026-10-31

### Añadido (Features)
- **Flujo Automatizado de Releases Multiplataforma**: Incorporado el workflow [`.github/workflows/release.yml`](.github/workflows/release.yml) para compilar, empaquetar y publicar automáticamente ejecutables nativos unificados para **Windows 10/11 x64** (`.zip`), **Linux x64** (`.tar.gz`) y **macOS Apple Silicon arm64** (`.tar.gz`) en cada nueva release de GitHub.
- **Aprovisionamiento Completo en Matriz de CI**: Soporte y validación continua en runners limpios de GitHub Actions para los 3 sistemas operativos (`ubuntu-latest`, `windows-latest`, `macos-latest`), aprovisionando bibliotecas del sistema de audio (ALSA `libasound2-dev`), transceptores SDR (`soapysdr-tools`, `libsoapysdr-dev` y `PothosSDR`) y subsistemas gráficos (X11, Wayland y OpenGL).

### Corregido (Fixes)
- **Congelamiento de WebAssembly en el Instrumento Virtual**: Migración del cálculo temporal de `std::time::Instant` a `web-time` en `VirtualSinkModal`, `TransmissionTabState` y `channel_effects`. Elimina el pánico de Rust (`time not implemented on this platform`) en navegadores web, permitiendo la renderización fluida del osciloscopio en cuadratura, espectrograma FFT con Peak Hold, cascada 2D y diagrama de constelación I/Q en WebAssembly.
- **Enrutamiento de Assets en GitHub Pages (Error 404)**: Configurado `public_url = "/signals-sdr/"` en `Trunk.toml` e inyectada la etiqueta canónica `<base data-trunk-public-url/>` en `web/index.html`. Los módulos `.js` y binarios `.wasm` ahora se resuelven correctamente bajo la subruta del repositorio sin buscar en la raíz del dominio.
- **Compilación Limpia de Trunk en CI**: Eliminada la directiva redundante de canonización `[watch].ignore = ["target"]` en `Trunk.toml` que causaba detenciones tempranas en runners donde la carpeta `target/` no existía al iniciar el build.
- **Estabilidad de Pruebas de Red RTL-TCP**: Añadida la opción `set_nodelay(true)` y sondeo reactivo con reintentos (`wait_gain`) en `test_rtl_tcp_gain_commands_by_index_and_direct`, previniendo fallos espurios causados por la latencia del programador de hilos del sistema operativo en runners bajo alta carga.

### Cambiado (Changed)
- **Migración Integral a Crates.io**: Todas las dependencias de codificadores y moduladores (`apt-encoder`, `lrpt-encoder`, `sstv-encoder`, `fm-modulator`, `am-modulator`) y abstracción de hardware SDR (`seify`) ahora apuntan al registro oficial de [crates.io](https://crates.io) en lugar de rutas de disco relativas locales (`path = "../..."`).
- **Autonomía y Compatibilidad con GitHub Workflows**: Los flujos de trabajo de CI/CD (`CI` multiplataforma en Linux/Windows/macOS, `deploy-pages` WebAssembly y `release`) y cualquier entorno externo de compilación ahora resuelven todas las dependencias sin requerir repositorios clonados en carpetas hermanas.
- **Soporte Nativo de Wayland y X11**: Activadas explícitamente las características `wayland` y `x11` en `eframe` para máxima compatibilidad gráfica en distribuciones Linux modernas y servidores gráficos tradicionales.

---

## [0.4.3] - 2026-10-26

### Corregido (Fixes)
- **Procesamiento Íntegro de Muestras I/Q en Efectos de Canal (Paso 3)**: Eliminado el límite artificial `limit` (300,000 / 600,000 muestras) en `dispatch_compute_channel_iq` que recortaba silenciosamente las señales moduladas a solo una fracción de su duración. En Desktop nativo, la totalidad de las muestras de la señal (ej. 17,596,560 muestras en señales largas de satélites o audio) se procesa íntegramente en un hilo de fondo del sistema operativo (`std::thread::spawn`), manteniendo una interfaz fluida a 60 FPS sin bloqueos.
- **Preservación Total de Señal en Transmisión (Paso 4)**: Al pasar al Paso 4 de Transmisión, la señal con efectos de canal (`processed_iq`) conserva exactamente el 100% de las muestras generadas, garantizando transmisiones y exportaciones completas sin cortes tempranos.
- **Navegación Reactiva Paso 3 -> Paso 4**: Incorporado el estado `pending_continue_to_tx` en `ChannelEffectsState`. Si el usuario pulsa *"Continuar a Transmisión"* mientras se están calculando los efectos en segundo plano, la interfaz muestra el estado en progreso y avanza automáticamente a Transmisión de manera fluida tan pronto el hilo finaliza.

### Añadido (Features)
- **Tasas de Muestreo Completas SDR# y SDR++ en RTL-TCP**: Ampliada la lista `RTL_SDR_SAMPLE_RATES` de 10 a 15 tasas estándar con cobertura total de los selectores de SDR# y SDR++: `0.25 MSps`, `0.90 MSps`, `1.024 MSps`, `1.4 MSps`, `1.536 MSps` (SDR++), `1.792 MSps` (SDR++), `1.8 MSps`, `1.92 MSps`, `2.048 MSps`, `2.16 MSps` (SDR++), `2.4 MSps`, `2.56 MSps` (SDR++), `2.8 MSps` (SDR#), `2.88 MSps` (SDR++) y `3.2 MSps`.
- **Test Unitario de Integridad para Señales de Gran Volumen**: Test `test_large_signal_preserves_length_without_truncation` en `src/channel/effects.rs` que valida que señales de más de un millón de muestras conservan su longitud exacta (1:1) al aplicar la cadena de canal.

---

## [0.4.2] - 2026-10-25

### Corregido (Fixes)
- **Piso de Ruido RTL-TCP a Bajas Ganancias**: Se incorporó el modelo de ruido de cuantización y térmico intrínseco del ADC RTL2832U de 8 bits ($\sigma_{\text{adc}} = 0.014$, equivalente a $\pm 1.5$ a $2$ LSBs continuos). Se elimina la línea muerta plana a -200 dBFS / -135 dBFS en SDR# y SDR++ cuando la ganancia se ajusta a 0.0 dB, manteniendo un piso de césped de ruido realista constante de ~ -75 dBFS a -70 dBFS.
- **Reloj de Transmisión RTL-TCP y Pacing**: La duración de los paquetes y el reloj de ritmo se sincronizan dinámicamente con la tasa de muestreo solicitada por el cliente SDR remoto mediante el comando `0x02` (`SET_SAMPLE_RATE`).
- **Panel Flexible de Ajustes en Escritorio**: Las tarjetas de los submenús de configuración en el panel secundario izquierdo ahora ocupan el 100% del ancho disponible (`ui.available_width()`), incorporando bordes redondeados M3 (10 px), padding simétrico y flecha/chevron derecho (`icons::ICON_CHEVRON_RIGHT`), manteniendo paridad visual con la experiencia móvil.

### Añadido (Features)
- **Tasas de Muestreo Estándar RTL-SDR**: Menú selector en el panel RTL-TCP con las tasas de muestreo estándar de SDR# y SDR++ (`0.25 MSps`, `0.90 MSps`, `1.024 MSps`, `1.4 MSps`, `1.8 MSps`, `1.92 MSps`, `2.048 MSps`, `2.4 MSps`, `2.56 MSps`, `3.2 MSps`) y botón de remuestreo automático con un solo clic.
- **Instrumento Virtual como Panel Flexible Integrado**: Se reemplazó la ventana modal flotante (`egui::Window`) por un panel flexible que se dibuja directamente en el área de trabajo derecha (`CentralPanel`). Ocupa el 100% del ancho y alto disponible sin expandirse fuera de la ventana ni tapar los menús laterales, incorporando una barra superior con selector de pestañas y botón de cierre `[X]` (`icons::ICON_CLOSE`) para regresar instantáneamente a la configuración del transmisor.

---

## [0.4.1] - 2026-10-25

### Añadido (Features)
- **Servidor RTL-TCP Didáctico**: Emulación del dongle RTL-SDR sobre puerto TCP 1234 con cabecera `RTL0` y soporte para SDR#, GQRX, SDR++, WebSDR y GNU Radio.
- **Soporte de Ganancia por Índice `0x0D` (`SET_TUNER_GAIN_BY_INDEX`)**: Implementación de los 29 pasos de ganancia del sintonizador R820T/R820T2 (0.0 dB a 49.6 dB) con framing TCP acumulativo libre de desalineación por fragmentación.
- **Simulación Logarítmica de Ganancia y Saturación**: Atenuación en decibelios reales ($10^{(\text{gain} - 38)/20}$), punto óptimo a 38 dB (0 dBFS nominal) y elevación exponencial del ruido térmico al exceder 38 dB.
- **Control de Bucle y Re-transmisión**: Toggle de repetición continua con emisión de piso de ruido AWGN continuo al terminar la señal y botón `Re-transmitir Señal` en caliente sin desconectar al cliente SDR.
- **Atenuación Docente Dinámica**: Deslizador de potencia TX de 0.0 dB a -60.0 dB con sincronización atómica en tiempo real.
- **Instrumento Virtual**:
  - Trazas independientes de Max Peak Hold (amarillo) y Min Peak Hold (magenta) con botón de reset.
  - Escalas dinámicas de los ejes X e Y con sliders de rango en dB y marcas de graduación adaptativas.
  - Opciones de FFT ampliadas hasta 16384 puntos (512 a 16384).
  - Resolución de cascada (waterfall) configurable desde 64 columnas hasta resolución nativa de la FFT.
  - Constelación I/Q calibrada con círculos concéntricos de referencia ($r=0.5, 1.0$) y marcas en $\pm 1.0$ y $\pm 0.5$ con zoom.
- **Navegación Móvil y Ajustes**: Pestaña independiente de "Apariencia y Tema" (Modo Claro/Oscuro), menú móvil de Ajustes como lista vertical de tarjetas y navegación a pantalla completa con botón flecha atrás.
- **Apertura de Enlaces en Navegador Nativo**: Lanzamiento confiable en Windows con `rundll32 url.dll,FileProtocolHandler`.
- **Visor de Imágenes Responsivo**: Encabezado en dos filas para anchos de pantalla móvil (< 550 px).

---

## [0.4.0] - 2026-10-24

### Añadido (Features)
- **Suite Integral de Transmisores y Moduladores**: NOAA APT, Meteor LRPT, ISS SSTV, Generic SSTV, Generic FM, Generic AM y Generic I/Q.
- **Streaming de Red GNU Radio**: Soporte TCP Server y UDP Sender en formatos Complex Float32 (`fc32`) y Complex Int16 (`sc16`).
- **Remuestreo Polifásico y DSP**: Remuestreador de muestras I/Q con interpolación cúbica Hermite.
- **Exportación Multi-formato**: Formatos WAV IQ 16-bit, SC16 Q11 (BladeRF), SC16 Full, Int8 (HackRF) y Float32.
