#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT_DIR}"

ARCH="$(uname -m)"
BIN_PATH="${ROOT_DIR}/target/release/signals-sdr"
APPDIR="${ROOT_DIR}/target/AppDir"
OUT_APPIMAGE="${ROOT_DIR}/Signals-SDR-${ARCH}.AppImage"

if [ ! -f "${BIN_PATH}" ]; then
    echo "==> Compilando signals-sdr en modo release..."
    cargo build --release --manifest-path "${ROOT_DIR}/Cargo.toml"
fi

echo "==> Preparando AppDir en ${APPDIR}..."
rm -rf "${APPDIR}"
mkdir -p \
    "${APPDIR}/usr/bin" \
    "${APPDIR}/usr/lib" \
    "${APPDIR}/usr/share/applications" \
    "${APPDIR}/usr/share/icons/hicolor/256x256/apps"

cp "${BIN_PATH}" "${APPDIR}/usr/bin/signals-sdr"
chmod +x "${APPDIR}/usr/bin/signals-sdr"

cp "${ROOT_DIR}/packaging/linux/AppRun" "${APPDIR}/AppRun"
chmod +x "${APPDIR}/AppRun"

cp "${ROOT_DIR}/packaging/linux/signals-sdr.desktop" "${APPDIR}/signals-sdr.desktop"
cp "${ROOT_DIR}/packaging/linux/signals-sdr.desktop" "${APPDIR}/usr/share/applications/signals-sdr.desktop"

cp "${ROOT_DIR}/assets/icon_256.png" "${APPDIR}/signals-sdr.png"
cp "${ROOT_DIR}/assets/icon_256.png" "${APPDIR}/usr/share/icons/hicolor/256x256/apps/signals-sdr.png"

# Empaquetar libSoapySDR.so* para portabilidad entre distros
SOAPY_COPIED=0
for lib_dir in /usr/lib64 /usr/lib/x86_64-linux-gnu /usr/lib/aarch64-linux-gnu /usr/lib /usr/local/lib64 /usr/local/lib; do
    if compgen -G "${lib_dir}/libSoapySDR.so*" > /dev/null; then
        echo "==> Empaquetando libSoapySDR desde ${lib_dir}..."
        cp -a "${lib_dir}"/libSoapySDR.so* "${APPDIR}/usr/lib/"
        SOAPY_COPIED=1
        break
    fi
done

if [ "${SOAPY_COPIED}" -eq 0 ]; then
    echo "ADVERTENCIA: No se encontró libSoapySDR.so* en las rutas estándar del sistema." >&2
fi

# Empaquetar módulos SoapySDR (modules0.8/*.so) y sus librerías SDR dependientes
MODULES_DEST="${APPDIR}/usr/lib/SoapySDR/modules0.8"
mkdir -p "${MODULES_DEST}"
MODULES_COPIED=0

copy_sdr_deps() {
    local target_bin="$1"
    ldd "${target_bin}" 2>/dev/null | awk '/=> \// {print $3}' | while read -r dep; do
        local base
        base="$(basename "${dep}")"
        # Excluir librerías base del sistema/gráficas/audio para mantener compatibilidad entre distros
        case "${base}" in
            libc.so*|libm.so*|libdl.so*|libpthread.so*|librt.so*|libstdc++.so*|libgcc_s.so*|ld-linux*|libSoapySDR.so*|\
            libGL*.so*|libEGL*.so*|libX11*.so*|libxcb*.so*|libwayland*.so*|\
            libdbus*.so*|libsystemd*.so*|libudev*.so*|libz.so*|libresolv.so*|libnsl.so*)
                continue
                ;;
        esac
        if [ -f "${dep}" ] && [ ! -e "${APPDIR}/usr/lib/${base}" ]; then
            cp -L "${dep}" "${APPDIR}/usr/lib/${base}"
        fi
    done
}

for mod_dir in \
    /usr/lib64/SoapySDR/modules0.8 \
    /usr/lib/x86_64-linux-gnu/SoapySDR/modules0.8 \
    /usr/lib/aarch64-linux-gnu/SoapySDR/modules0.8 \
    /usr/lib/SoapySDR/modules0.8 \
    /usr/local/lib64/SoapySDR/modules0.8 \
    /usr/local/lib/SoapySDR/modules0.8; do
    if [ -d "${mod_dir}" ] && compgen -G "${mod_dir}/*.so" > /dev/null; then
        echo "==> Empaquetando módulos SoapySDR desde ${mod_dir}..."
        for mod in "${mod_dir}"/*.so; do
            cp -a "${mod}" "${MODULES_DEST}/"
            copy_sdr_deps "${mod}"
            MODULES_COPIED=$((MODULES_COPIED + 1))
        done
        break
    fi
done

echo "==> Empaquetando dependencias del binario (ej. libasound)..."
copy_sdr_deps "${APPDIR}/usr/bin/signals-sdr"

# winit carga libxkbcommon vía dlopen (no aparece en ldd), empaquetarla explícitamente
for lib_dir in /usr/lib64 /usr/lib/x86_64-linux-gnu /usr/lib/aarch64-linux-gnu /usr/lib; do
    if [ -e "${lib_dir}/libxkbcommon.so.0" ] && [ ! -e "${APPDIR}/usr/lib/libxkbcommon.so.0" ]; then
        cp -L "${lib_dir}/libxkbcommon.so.0" "${APPDIR}/usr/lib/libxkbcommon.so.0"
        if [ -e "${lib_dir}/libxkbcommon-x11.so.0" ]; then
            cp -L "${lib_dir}/libxkbcommon-x11.so.0" "${APPDIR}/usr/lib/libxkbcommon-x11.so.0"
        fi
        break
    fi
done

if [ -d "/usr/share/X11/xkb" ]; then
    mkdir -p "${APPDIR}/usr/share/X11"
    cp -a "/usr/share/X11/xkb" "${APPDIR}/usr/share/X11/"
fi

echo "==> Módulos SoapySDR empaquetados: ${MODULES_COPIED}"

# Descargar appimagetool si no está disponible en PATH
APPIMAGETOOL_BIN="$(command -v appimagetool || true)"
if [ -z "${APPIMAGETOOL_BIN}" ]; then
    APPIMAGETOOL_BIN="/tmp/appimagetool-${ARCH}.AppImage"
    if [ ! -x "${APPIMAGETOOL_BIN}" ]; then
        echo "==> Descargando appimagetool para ${ARCH}..."
        curl -fSL -o "${APPIMAGETOOL_BIN}" \
            "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-${ARCH}.AppImage"
        chmod +x "${APPIMAGETOOL_BIN}"
    fi
fi

echo "==> Generando ${OUT_APPIMAGE}..."
rm -f "${OUT_APPIMAGE}"
ARCH="${ARCH}" "${APPIMAGETOOL_BIN}" --appimage-extract-and-run "${APPDIR}" "${OUT_APPIMAGE}"
chmod +x "${OUT_APPIMAGE}"

echo "==> AppImage generado correctamente: ${OUT_APPIMAGE}"
