#!/usr/bin/env bash
set -euo pipefail
project_dir="$(cd "$(dirname "$0")/.." && pwd)"
runtime_dir="$project_dir/target/ocr-runtime"
mkdir -p "$runtime_dir"
curl --fail --location --silent --show-error https://github.com/bblanchon/pdfium-binaries/releases/download/chromium/8165/pdfium-linux-x64.tgz -o "$runtime_dir/pdfium.tgz"
printf '%s  %s\n' ba7865e16c0271daab75256790be06c26272190afe6e2a70eae0bb39bb99089c "$runtime_dir/pdfium.tgz" | sha256sum -c -
tar -xzf "$runtime_dir/pdfium.tgz" -C "$runtime_dir"
ln -sfn lib/libpdfium.so "$runtime_dir/libpdfium.so"
# Use the same patched engine as Windows, rather than the host's older engine.
# Leptonica/codecs remain distribution-managed on this development platform.
curl --fail --location --silent --show-error --retry 2 \
  https://github.com/tesseract-ocr/tesseract/archive/refs/tags/5.5.5.tar.gz \
  -o "$runtime_dir/tesseract-5.5.5.tar.gz"
printf '%s  %s\n' 550ec98393e213b49e530e5f3c5f0153c85eeb2bc885d1453320e13aecd37eec2b9260bb411bc78b76592c9ca8c39c35f765bebe04336bc5d1e3eb4b3fc258bb "$runtime_dir/tesseract-5.5.5.tar.gz" | sha512sum -c -
tar -xzf "$runtime_dir/tesseract-5.5.5.tar.gz" -C "$runtime_dir"
cmake -S "$runtime_dir/tesseract-5.5.5" -B "$runtime_dir/tesseract-build" -G Ninja \
  -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=ON -DBUILD_TRAINING_TOOLS=OFF \
  -DBUILD_TESTS=OFF -DDISABLED_LEGACY_ENGINE=ON -DGRAPHICS_DISABLED=ON \
  -DDISABLE_CURL=ON -DDISABLE_ARCHIVE=ON -DOPENMP_BUILD=OFF -DENABLE_NATIVE=OFF \
  -DENABLE_LTO=OFF -DENABLE_CCACHE=OFF -DENABLE_PRECOMPILED_HEADERS=OFF
cmake --build "$runtime_dir/tesseract-build" --target libtesseract --parallel 2
ln -sfn tesseract-build/libtesseract.so.5.5.5 "$runtime_dir/libtesseract.so.5"
curl --fail --location --silent --show-error https://raw.githubusercontent.com/tesseract-ocr/tessdata_fast/87416418657359cb625c412a48b6e1d6d41c29bd/eng.traineddata -o "$runtime_dir/eng.traineddata"
printf '%s  %s\n' 7d4322bd2a7749724879683fc3912cb542f19906c83bcc1a52132556427170b2 "$runtime_dir/eng.traineddata" | sha256sum -c -
printf 'For development: export COMPLYPH_OCR_DIR=%q\n' "$runtime_dir"
