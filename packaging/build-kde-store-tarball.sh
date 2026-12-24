#!/usr/bin/env bash
set -euo pipefail

RAIZ="$(cd "$(dirname "$0")/.." && pwd)"
cd "$RAIZ"

VERSION="$(awk -F'"' '/^version = /{print $2; exit}' Cargo.toml)"
if [[ -z "$VERSION" ]]; then
  echo "No se pudo leer version de Cargo.toml" >&2
  exit 1
fi

OUT_DIR="${RAIZ}/dist"
STAGE_NAME="gea-${VERSION}-linux-x86_64"
STAGE="${OUT_DIR}/${STAGE_NAME}"
TARBALL="${OUT_DIR}/${STAGE_NAME}.tar.gz"
CHECKSUM="${TARBALL}.sha256"

echo "Compilando Gea ${VERSION} en modo release..."
cargo build --release --locked

rm -rf "$STAGE" "$TARBALL" "$CHECKSUM"
mkdir -p "${STAGE}/icons/hicolor/scalable/apps"

install -Dm755 target/release/gea "${STAGE}/gea"
install -Dm644 data/io.pilahito.Gea.desktop "${STAGE}/io.pilahito.Gea.desktop"
install -Dm644 data/io.pilahito.Gea.metainfo.xml "${STAGE}/io.pilahito.Gea.metainfo.xml"
install -Dm644 data/icons/hicolor/scalable/apps/io.pilahito.Gea.svg "${STAGE}/icons/hicolor/scalable/apps/io.pilahito.Gea.svg"
install -Dm644 LICENSE "${STAGE}/LICENSE"
install -Dm644 README.md "${STAGE}/README.md"
[[ -f README.es.md ]] && install -Dm644 README.es.md "${STAGE}/README.es.md"

tar -C "$OUT_DIR" -czf "$TARBALL" "$STAGE_NAME"
(cd "$OUT_DIR" && sha256sum "${STAGE_NAME}.tar.gz" > "${STAGE_NAME}.tar.gz.sha256")
rm -rf "$STAGE"

echo "Paquete KDE Store / Pling generado:"
echo "  ${TARBALL}"
echo "  ${CHECKSUM}"
cat "$CHECKSUM"
