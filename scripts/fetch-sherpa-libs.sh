#!/bin/sh
# fetch-sherpa-libs.sh — download the prebuilt sherpa-onnx static libraries
# (which include ONNX Runtime) that the sherpa-onnx-sys crate links, and
# verify them against pinned sha256 hashes BEFORE the build uses them.
#
# Without this, sherpa-onnx-sys's build script downloads the archive itself
# with no checksum check. Point it at the verified copy instead:
#
#   dir=$(scripts/fetch-sherpa-libs.sh)
#   SHERPA_ONNX_ARCHIVE_DIR="$dir" cargo build --release --locked
#
# Usage: fetch-sherpa-libs.sh [out-dir]   (default: ./.sherpa-archives)
# Prints the directory to use as SHERPA_ONNX_ARCHIVE_DIR on stdout.
#
# When bumping sherpa-onnx-sys in Cargo.lock, update VERSION and both
# hashes (download each archive, check it, record its sha256 here).
set -eu

VERSION="2.0.1"
SHA_X64="55cfadf65ba50d0afc1a802b7a337942819e51c94a5b5a384def1978f7c70871"
SHA_AARCH64="b6c6090e40fd18d6812f04fe21260602cd1223d7b5e83ad39dab87ad7c1c031d"

OUT_DIR="${1:-./.sherpa-archives}"

case "$(uname -m)" in
    x86_64) ARCH="linux-x64"; SHA="$SHA_X64" ;;
    aarch64|arm64) ARCH="linux-aarch64"; SHA="$SHA_AARCH64" ;;
    *) echo "fetch-sherpa-libs: unsupported architecture $(uname -m)" >&2; exit 1 ;;
esac

FILE="sherpa-onnx-v${VERSION}-${ARCH}-static-lib.tar.bz2"
URL="https://github.com/k2-fsa/sherpa-onnx/releases/download/v${VERSION}/${FILE}"

mkdir -p "$OUT_DIR"
if [ ! -f "$OUT_DIR/$FILE" ]; then
    curl -fsSL --proto '=https' --tlsv1.2 -o "$OUT_DIR/$FILE.part" "$URL" >&2
    mv "$OUT_DIR/$FILE.part" "$OUT_DIR/$FILE"
fi
if ! (cd "$OUT_DIR" && echo "$SHA  $FILE" | sha256sum -c - >&2); then
    echo "fetch-sherpa-libs: CHECKSUM MISMATCH for $FILE — removing it" >&2
    rm -f "$OUT_DIR/$FILE"
    exit 1
fi
(cd "$OUT_DIR" && pwd)
