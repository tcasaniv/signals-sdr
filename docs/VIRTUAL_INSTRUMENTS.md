# Instrumento Virtual de Laboratorio y Servidor RTL-TCP

## 1. Instrumento Virtual de Laboratorio (VSA)

Integrado directamente en el área de trabajo derecha sin modales flotantes invasivos:

- **Espectro RF (FFT):** Analizador de magnitud en dBFS con ventanas configurables (Hann, Hamming, Blackman, Flat-Top, Rectangular), retención de picos (`Max/Min Peak Hold`), promedio de trazas y marcadores interactivos.
- **Cascada Espectral (Waterfall):** Representación 2D tiempo-frecuencia calibrada en tiempo real según la velocidad de reproducción (`0.1x` a `10.0x`), con marcadores temporales dinámicos y auto-escala.
- **Dominio del Tiempo:** Osciloscopio en cuadratura para inspeccionar $I(t)$, $Q(t)$ y envolvente $|IQ|$, con cursores $\Delta t / \Delta V$ y trigger configurable.
- **Diagrama de Constelación I/Q y Ojo:**
  - Modo símbolos con selección de **SPS** (*Samples Per Symbol*).
  - Alineación automática **OQPSK** ($Q = T_s/2$) para señales como Meteor LRPT.
  - Sintonización de fase, apertura de ojo y desrotación continua de portadora.
- **Exportación PNG:** Captura en alta resolución de cualquier pestaña activa.

---

## 2. Servidor RTL-TCP Didáctico Integrado

- Emulación completa de un dongle **RTL-SDR** en `127.0.0.1:1234` con cabecera oficial `RTL0` (sintonizador Rafael Micro R820T).
- Compatible de inmediato con **SDR#**, **SDR++**, **GQRX**, **WebSDR** y **GNU Radio**.
- Soporte de comandos de ganancia (`0x0D` indexada de 0.0 a 49.6 dB y `0x04` directa en décimas de dB) con piso de ruido de dither realista (~`-75 dBFS`).
- **15 tasas de muestreo estándar** (`0.25 MSps` a `3.2 MSps`) con sincronización dinámica de *pacing*.
