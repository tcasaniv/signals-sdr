# Guía de Compilación y Desarrollo

Instrucciones para compilar **Signals SDR** desde el código fuente y configurar los controladores SDR en cada plataforma.

## Requisitos Comunes
- [Rust](https://rustup.rs/) (toolchain estable actualizado)
- `git`

```bash
git clone https://github.com/tcasaniv/signals-sdr.git
cd signals-sdr
```

---

## Windows

1. **Toolchain C/C++:** Instala [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) con la carga *Desarrollo para el escritorio con C++*.
2. **SoapySDR (opcional, solo para PlutoSDR / LimeSDR / USRP / bladeRF):**
   - Instala **Radioconda** (recomendado) o **PothosSDR** (puedes usar el asistente `scripts/instalar-controladores-sdr.bat`).
   - Agrega la carpeta `bin` al `PATH` del sistema (ej. `C:\Users\<usuario>\radioconda\Library\bin` o `C:\Program Files\PothosSDR\bin`), o selecciónala luego en **Ajustes > Controlador SoapySDR**.
   - *Nota:* **HackRF One** funciona directo por USB mediante el backend **Seify Nativo** sin requerir SoapySDR.
3. **Compilar:**
   ```powershell
   cargo build --release
   ```

---

## Linux

### 1. Dependencias de Compilación

- **Debian / Ubuntu:**
  ```bash
  sudo apt-get update && sudo apt-get install -y \
    build-essential pkg-config curl git file \
    libasound2-dev libudev-dev \
    libx11-dev libxcursor-dev libxcb1-dev libxkbcommon-dev libwayland-dev \
    libsoapysdr-dev soapysdr-tools
  ```
- **Fedora / RHEL:**
  ```bash
  sudo dnf install -y \
    gcc gcc-c++ pkgconf-pkg-config curl git file \
    alsa-lib-devel systemd-devel \
    libX11-devel libXcursor-devel libxcb-devel libxkbcommon-devel wayland-devel \
    SoapySDR-devel
  ```
- **Arch Linux:**
  ```bash
  sudo pacman -S --needed \
    base-devel pkgconf curl git file \
    alsa-lib systemd-libs \
    libx11 libxcursor libxcb libxkbcommon wayland \
    soapysdr
  ```

### 2. Módulos SoapySDR por Dispositivo

| Dispositivo | Debian / Ubuntu (`apt`) | Fedora (`dnf`) | Arch (`pacman`) |
| :--- | :--- | :--- | :--- |
| **HackRF One** *(también en Seify Nativo)* | `soapysdr-module-hackrf` | *Compilar (`SoapyHackRF`) / Radioconda* | `soapyhackrf` |
| **RTL-SDR** | `soapysdr-module-rtlsdr` | `soapy-rtlsdr` | `soapyrtlsdr` |
| **PlutoSDR** | `soapysdr-module-plutosdr` *(Ubuntu 26.04+)* | *Compilar (`SoapyPlutoSDR`) / Radioconda* | `soapyplutosdr` |
| **USRP (UHD)** | `soapysdr-module-uhd` | `soapy-uhd` | `soapyuhd` |
| **Airspy / AirspyHF** | `soapysdr-module-airspy` / `-airspyhf` | `soapy-airspyhf` | `soapyairspy` |
| **bladeRF** | `soapysdr-module-bladerf` | *Compilar (`SoapyBladeRF`) / Radioconda* | `soapybladerf` |
| **LimeSDR** | `soapysdr-module-lms7` | *Compilar (`LimeSuite`) / Radioconda* | `limesuite` |

### 3. Compilar y Empaquetar
```bash
# Binario nativo
cargo build --release

# AppImage portable (incluye libSoapySDR y módulos instalados en el sistema)
./scripts/build-appimage.sh
```

---

## macOS (Apple Silicon)

1. **Dependencias:**
   ```bash
   brew install soapysdr pkg-config
   ```
   *(Para módulos adicionales, instala los paquetes correspondientes de Homebrew o Radioconda).*
2. **Compilar:**
   ```bash
   cargo build --release
   ```

---

## WebAssembly (`wasm32`)

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk

# Servidor de desarrollo local
trunk serve

# Build de producción (genera dist/)
trunk build --release
```
