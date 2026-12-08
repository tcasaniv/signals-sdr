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
