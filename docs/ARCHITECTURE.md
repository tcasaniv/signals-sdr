# Arquitectura del Sistema y Modalidades de Despliegue

Este documento describe la arquitectura modular de **Signals SDR**, el flujo de datos de procesamiento digital de señales (DSP), los subsistemas de transmisión por hardware/red y las tres modalidades de ejecución contempladas en el proyecto (Escritorio Nativo, Servidor LAN y WebAssembly Estático).

---

## 1. Visión General de la Arquitectura

**Signals SDR** está construido en **Rust** con una arquitectura modular organizada en capas.

### 1.1. Flujo General de Señal

```mermaid
flowchart LR
    A["1. Fuente<br/>(Imagen, Audio, Datos, I/Q)"] --> B["2. Codificación / Modulación<br/>(Pipelines + Moduladores)"]
    B --> C["3. Efectos de Canal<br/>(AWGN, Doppler, Fading)"]
    C --> D["4. Destino<br/>(SDR, Red, Archivo I/Q)"]
    C -.-> E["Instrumento Virtual<br/>(Espectro, Cascada, Ojo, Constelación)"]
```

### 1.2. Capas y Dependencias del Sistema

```mermaid
flowchart TD
    subgraph UI["Capa de Interfaz (egui / eframe / egui_icons)"]
        App["app.rs · Navegación · Catálogo · Ajustes"]
        View["signal-instrument<br/>(Espectro, Cascada, Osciloscopio, Ojo, Constelación, Tema)"]
    end

    subgraph Core["Orquestación (signals-sdr)"]
        Pipelines["src/pipelines/<br/>10 pipelines didácticos"]
        Config["src/config.rs<br/>Configuración y rutas SoapySDR"]
        Tx["src/sdr/worker.rs<br/>Controlador de transmisión"]
    end

    subgraph DSP["Crates de Procesamiento y E/S"]
        Enc["Codificadores Sat/SSTV<br/>apt-encoder · lrpt-encoder · sstv-encoder"]
        Mod["Moduladores<br/>fm · am · cw · ask · fsk · psk · signal-generator"]
        Ch["rf-channels<br/>Efectos de canal RF"]
        IO["iq-files · hound · symphonia · rodio<br/>Archivos I/Q y audio"]
    end

    subgraph Out["Crates de Emisión"]
        HW["seify (HackRF, bladeRF, USRP, Dummy) · SoapySDR"]
        Net["sdr-network<br/>(RTL-TCP, GNU Radio UDP/TCP)"]
    end

    App --> Pipelines
    App --> View
    App --> Config
    Pipelines --> Enc & Mod & Ch & IO
    Pipelines --> Tx
    Tx --> HW & Net
```

### 1.3. Crates y Rol en Signals SDR

| Categoría | Crate | Función en Signals SDR |
| :--- | :--- | :--- |
| **Interfaz gráfica** | `egui`, `eframe`, `egui_extras`, `egui_icons` | Renderizado multiplataforma, diseño responsivo e iconografía Material Icons |
| **Instrumentación** | `signal-instrument` | Espectro FFT, cascada, osciloscopio, diagrama de ojo, constelación, espectrograma, tema y paletas |
| **Codificación** | `apt-encoder`, `lrpt-encoder`, `sstv-encoder` | Generación de tramas NOAA APT, METEOR LRPT y modos SSTV (ISS / Genérico) |
| **Modulación** | `fm-modulator`, `am-modulator`, `cw-modulator` | Modulación analógica FM/AM y código Morse (CW) |
| **Modulación digital** | `ask-modulator`, `fsk-modulator`, `psk-modulator`, `signal-generator` | Modulaciones OOK/ASK, FSK, BPSK/QPSK, ondas sintéticas y ruido |
| **Canal RF** | `rf-channels` | Simulación de AWGN, desplazamiento Doppler, desvanecimiento y presets de canal |
| **Archivos y audio** | `iq-files`, `image`, `hound`, `symphonia`, `rodio` | Importación/exportación de archivos I/Q, imágenes y reproducción/decodificación de audio |
| **Hardware y red** | `seify`, `sdr-network` | Transmisión en hardware SDR (HackRF, bladeRF, USRP, SoapySDR, Dummy), servidor RTL-TCP y streaming GNU Radio UDP/TCP |

---

## 2. Descripción de Componentes Clave

### 2.1. Pipelines Didácticos de Señal (`src/pipelines/`)
Cada transmisor implementa un ciclo pedagógico transparente e interactivo:

1. **NOAA APT (`apt.rs`):** Escala de grises $\to$ Trama analógica APT (2080 px/línea con sincro A/B, marcas de minuto y telemetría) $\to$ Subportadora AM a 2400 Hz $\to$ Modulación FM I/Q (17 kHz de desviación).
2. **METEOR LRPT (`lrpt.rs`):** Compresión JPEG DCT $8\times 8$ $\to$ Empaquetado CCSDS (Space Packet y VCDU) $\to$ Reed-Solomon (255,223) $\to$ Scrambler CCSDS $\to$ Convolucional FEC ($k=7, r=1/2$) $\to$ Modulación digital OQPSK a 72 ksps.
3. **ISS SSTV (`iss_sstv.rs`):** Modos oficiales conmemorativos de la Estación Espacial Internacional (Robot 36, PD 120, Martin 1) modulados en FM estrecha (5 kHz) a 288 kHz.
4. **Generic SSTV (`generic_sstv.rs`):** Soporte completo para 11 modos de radioaficionados: Martin 1/2, Scottie 1/2/DX, Robot 36/72, PD 120/180/290, Monocromo BW 8/12 con síntesis analógica de tonos VIS.
5. **Generic FM (`generic_fm.rs`):** Broadcast comercial WFM (75 kHz), comunicaciones VHF/UHF NFM (5 kHz), filtro de pre-énfasis analógico de 50 µs / 75 µs y traslación IF.
6. **Generic AM (`generic_am.rs`):** DSB-FC con índice $m$ regulable, DSB-SC y Banda Lateral Única (SSB USB / LSB) sintetizada mediante transformada analítica de Hilbert.
7. **Generic I/Q (`generic_iq.rs`):** Gestor de grabaciones I/Q pregrabadas con análisis FFT, suite de acondicionamiento digital en Paso 2 (filtro FIR pasa-bajos Hann, corrección de desbalance y ortogonalidad Gram-Schmidt, inversión espectral I/Q, AGC y squelch) y bypass didáctico.
8. **NOAA HRPT Didáctico (`hrpt.rs`):** Modulador digital BPSK y codificación Manchester Split-Phase-L a 665.4 kbps en banda L (1.7 GHz).

---

### 2.2. Simulación de Canal Físico en Segundo Plano (`src/channel/`)
La etapa de degradación física modela las perturbaciones del medio de propagación antes de la emisión:
- **AWGN:** Inyección de ruido térmico con control estricto de relación señal a ruido ($\text{SNR}_{\text{dB}}$) de $-10\text{ dB}$ a $+40\text{ dB}$, empleando la transformada de Box-Muller sobre el generador `FastRng`.
- **Efecto Doppler Satelital:** Simulación de paso orbital LEO mediante curva tangencial hiperbólica $f_{\text{doppler}}(t) = -f_{\text{max}} \tanh((t - t_0)/\tau)$ con desviación de hasta $\pm 3\text{ kHz}$.
- **Desvanecimiento Multitrayecto:** Fading Rician (con línea de vista directa LOS y factor $K_{\text{dB}}$) y Rayleigh (sin visión directa NLOS) con filtro de ensanchamiento Doppler (*Doppler spread*).
- **Procesamiento Asíncrono no Destructivo:** En Desktop nativo, la función `dispatch_compute_channel_iq` delega el cálculo a un hilo secundario del sistema operativo (`std::thread::spawn`). **No existe recorte de muestras (`limit`)**, garantizando que el 100% de la señal generada (ej. 17.5M+ muestras) se conserve íntegra para su posterior transmisión.

---

### 2.3. Subsistema de Hardware SDR y Transmisión por Red (`src/sdr/`)

```mermaid
flowchart LR
    MuestrasIQ["Muestras I/Q Procesadas<br/>(Canal Físico Completo)"] --> SwitchDestino{"Destino Seleccionado"}

    SwitchDestino -->|Hardware SDR| SeifyWorker["SdrTransmissionController<br/>(Doble búfer / Hilo Seify)"]
    SwitchDestino -->|RTL-TCP| RtlTcpServer["NetworkTxController<br/>(Servidor TCP 1234)"]
    SwitchDestino -->|GNU Radio| UdpStreamer["NetworkTxController<br/>(Socket UDP)"]
    SwitchDestino -->|Archivo| ExportIq["export_iq_file<br/>(WAV / RAW / SC16)"]

    SeifyWorker --> Drivers["HackRF / bladeRF / USRP"]
    RtlTcpServer --> SDR_Clients["SDR# / SDR++ / GQRX"]
    UdpStreamer --> GRC["GNU Radio Companion"]
```

#### Servidor RTL-TCP Didáctico
- **Protocolo de Enlace:** Escucha en `0x00.0x00.0x00.0x00:1234`. Al conectarse un cliente SDR (SDR#, SDR++, GQRX, etc.), envía un encabezado de 12 bytes:
  - `b"RTL0"` (4 bytes mágicos).
  - Tipo de sintonizador `5` (uint32_be): Rafael Micro R820T.
  - Cantidad de pasos de ganancia `29` (uint32_be).
- **Framing Acumulativo de Comandos:** Buffer de lectura acumulativa que procesa tramas de 5 bytes (1 byte código de comando + 4 bytes parámetro big-endian):
  - `0x01` (`SET_FREQUENCY`): Actualiza la frecuencia portadora sintonizada.
  - `0x02` (`SET_SAMPLE_RATE`): Actualiza la tasa de muestreo y sincroniza dinámicamente el reloj de *pacing* de los paquetes.
  - `0x03` (`SET_GAIN_MODE`): Conmuta entre ganancia automática (Tuner AGC) y control manual.
  - `0x04` (`SET_GAIN`): Configura la ganancia directa en décimas de dB (0 a 496).
  - `0x0D` (`SET_TUNER_GAIN_BY_INDEX`): Selecciona uno de los 29 escalones oficiales de ganancia del chip R820T (0.0 dB a 49.6 dB).
- **Modelo Físico de Atenuación y Dither:**
  - Atenuación logarítmica real en decibelios ($10^{(\text{gain}-38)/20}$), con saturación progresiva por encima del punto óptimo de 38 dB.
  - Dither continuo del ADC RTL2832U de 8 bits ($\sigma_{\text{adc}} = 0.014$, equivalente a $\pm 1.5$ LSBs) que mantiene un piso de ruido constante de **~ -75 dBFS**, eliminando la línea muerta plana a -200 dBFS.

---

### 2.4. Instrumento Virtual de Laboratorio (`src/ui/virtual_sink.rs`)
Se renderiza de manera nativa dentro del área de trabajo derecha (`CentralPanel`) ocupando el 100% del ancho y alto disponible, sin modales flotantes invasivos:
- **Barra Superior Integrada:** Botones de cambio de pestaña con píldoras M3 y botón de cierre `[X]` (`icons::ICON_CLOSE`) que regresa instantáneamente a la configuración del transmisor.
- **5 Modos de Análisis:**
  1. *Espectro RF (FFT):* Transformada rápida de Fourier con retención de picos máximos y mínimos, escalas dB configurables y sub-barra responsiva en 2 filas.
  2. *Cascada (Waterfall):* Desplazamiento bidimensional en falso color con múltiples resoluciones configurables.
  3. *Dominio del Tiempo:* Osciloscopio en cuadratura para señales $I(t)$, $Q(t)$ y su envolvente $|IQ|$ con control de ventana en muestras.
  4. *Constelación I/Q Avanzada:* Modo Símbolos con decimación a tasa de baudios (SPS 1 a 16), compensación de retardo OQPSK ($T_s/2$), sintonización micrométrica con centrado automático `Auto Ojo`, desrotación angular continua de portadora $\theta$, conmutación de escala de potencia física unitaria RF ($E_s=1.0$) vs. grilla teórica ($\pm 1.0$), y cursor interactivo con lectura precisa del plano complejo ($I, Q, |s|, \theta, \text{dBFS}$).
  5. *Métricas y Telemetría:* Potencia pico (dBFS), RMS, factor de cresta PAPR, balance DC y aislamiento de portadora.
- **Exportación de Laboratorio en Alta Resolución (1080p PNG):** Renderizado directo de informes anotados con encabezado institucional, parámetros de RF y metadatos de configuración en vivo.
- **Diseño Responsivo Integral:** Sub-barras contextuales atómicas sin quiebre vertical en pantallas estrechas y barra de reproducción adaptativa en 3 niveles con slider a ancho completo en móviles.

---

### 2.5. Portabilidad y Desacoplamiento de SoapySDR en Windows
Para evitar errores de inicio en equipos Windows donde no existan instalaciones previas de controladores SDR:
- **Delay-Loading (`/DELAYLOAD:SoapySDR.dll`):** Enlace dinámico retrasado mediante directivas del linker de MSVC, evitando la carga estática de `SoapySDR.dll` durante la inicialización del proceso.
- **Escaneo Dinámico y Resolución en Runtime:** Búsqueda silenciosa en rutas conocidas de **Radioconda**, **PothosSDR** y entornos Conda, incorporando dinámicamente la carpeta de binarios al cargador de Windows (`SetDllDirectoryW` y actualización de variable `PATH`).
- **Selector Manual y Estado:** Tarjeta interactiva en Ajustes con detección inmediata, conmutación entre entornos y supresión de advertencias espurias de controladores inactivos (ej. servicio SDRplay).

## 3. Modalidades de Ejecución y Despliegue

Signals SDR está concebido para operar bajo **tres modalidades complementarias**:

```mermaid
flowchart LR
    A["Signals SDR"] --> B["1. Escritorio Nativo (Default)<br/>Windows / Linux / macOS"]
    A --> C["2. Servidor LAN (--serve)<br/>Raspberry Pi / PC anfitriona"]
    A --> D["3. WebAssembly Estático<br/>GitHub Pages + Dominio Personalizado"]

    B --> B1["Acceso USB SDR Nativo Directo<br/>Máximo rendimiento DSP"]
    C --> C1["Control Inalámbrico Wi-Fi<br/>Celular, Tablet, iPad, Laptop"]
    D --> D1["Laboratorio en Navegador Web<br/>Generación DSP + Descarga I/Q"]
```

### Modalidad 1: Escritorio Nativo (Predeterminada)
- **Invocación:** `cargo run --release`.
- **Ventajas:** Máximo rendimiento DSP multinúcleo nativo, acceso directo a hardware SDR por USB (HackRF, bladeRF, USRP, SoapySDR), servidor RTL-TCP y organización automática de carpetas en disco.

### Modalidad 2: Servidor Web LAN (`--serve`)
- **Invocación:** `cargo run --release -- --serve --port 8080 --bind 0.0.0.0`.
- **Ventajas:** Permite conectar los transceptores SDR a una computadora fija o Raspberry Pi y controlar la suite inalámbricamente desde cualquier dispositivo móvil o tablet en la misma red Wi-Fi, manteniendo el control sobre el hardware SDR físico.

### Modalidad 3: WebAssembly Estático (GitHub Pages / Web)
- **Compilación:** `trunk build --release --no-default-features`.
- **Ventajas:** Ejecución autónoma en el navegador web del usuario a 60 FPS mediante WebGL/WebGPU Canvas y Web Audio API, ideal para demostraciones sin necesidad de instalación local.
