#!/bin/sh
# Build .deb and .rpm packages from built binaries using nfpm.
#
# Usage: build-packages.sh <bin-dir> <version> <deb-arch> <rpm-arch> <triplet> <out-dir>
#   bin-dir  — directory containing sd_voicegarden-spd, voicegarden-spd,
#              and voicegarden-spd.conf (sample config)
#
# Local-only build: the packages ship no cloud helper and NO install/remove
# scriptlets (nothing runs as root at install time). speech-dispatcher
# auto-detects the module from its system module directory; if your
# /etc/speech-dispatcher/speechd.conf registers modules with AddModule
# lines, add ours by hand (see README).
#   deb-arch — amd64 | arm64
#   rpm-arch — x86_64 | aarch64
#   triplet  — x86_64-linux-gnu | aarch64-linux-gnu
#
# Outputs <out-dir>/voicegarden-spd_<version>_<deb-arch>.deb and
#         <out-dir>/voicegarden-spd-<version>.<rpm-arch>.rpm
set -eu

BIN_DIR="$1"; VERSION="$2"; DEB_ARCH="$3"; RPM_ARCH="$4"; TRIPLET="$5"; OUT_DIR="$6"

[ -x "$BIN_DIR/sd_voicegarden-spd" ] || { echo "missing $BIN_DIR/sd_voicegarden-spd (build first)" >&2; exit 1; }
[ -x "$BIN_DIR/voicegarden-spd" ] || { echo "missing $BIN_DIR/voicegarden-spd" >&2; exit 1; }
CONF="$BIN_DIR/voicegarden-spd.conf"
[ -f "$CONF" ] || CONF="$(dirname "$0")/../config/voicegarden-spd.conf"
[ -f "$CONF" ] || { echo "sample config not found" >&2; exit 1; }
# nfpm rejects paths containing "..": hand it absolute paths.
BIN_DIR="$(cd "$BIN_DIR" && pwd)"
CONF="$(cd "$(dirname "$CONF")" && pwd)/$(basename "$CONF")"
REPO_DIR="$(cd "$(dirname "$0")/.." && pwd)"
LICENSE_FILE="$REPO_DIR/LICENSE"
NOTICES_FILE="$REPO_DIR/packaging/licenses/THIRD_PARTY_LICENSES.txt"
[ -f "$LICENSE_FILE" ] && [ -f "$NOTICES_FILE" ] \
    || { echo "LICENSE or THIRD_PARTY_LICENSES.txt missing" >&2; exit 1; }

mkdir -p "$OUT_DIR"

# ---- nfpm (single static binary; cache or download + verify) --------------
# sha256 values match goreleaser's published checksums.txt for v2.43.0.
NFPM_DIR="${NFPM_DIR:-$OUT_DIR/.nfpm}"
NFPM_VER="2.43.0"
case "$(uname -m)" in
    x86_64) NFPM_ARCH="x86_64"; NFPM_SHA="a80d5f724ed70b192ffa8a2bde469c013cef559c8afa3441eb51dd9a918beb6b" ;;
    aarch64|arm64) NFPM_ARCH="arm64"; NFPM_SHA="cfafa3bee852c45a52f2ebbfb063d715235f934d082dc64301a1b9957f3a4032" ;;
    *) echo "unsupported build host: $(uname -m)" >&2; exit 1 ;;
esac
NFPM="$NFPM_DIR/nfpm"
if [ ! -x "$NFPM" ]; then
    mkdir -p "$NFPM_DIR"
    tarball="nfpm_${NFPM_VER}_Linux_${NFPM_ARCH}.tar.gz"
    url="https://github.com/goreleaser/nfpm/releases/download/v${NFPM_VER}/${tarball}"
    curl -fsSL --proto '=https' --tlsv1.2 -o "$NFPM_DIR/$tarball" "$url"
    (cd "$NFPM_DIR" && echo "$NFPM_SHA  $tarball" | sha256sum -c -) \
        || { echo "nfpm checksum mismatch" >&2; rm -f "$NFPM_DIR/$tarball"; exit 1; }
    tar -xzf "$NFPM_DIR/$tarball" -C "$NFPM_DIR" nfpm
    chmod +x "$NFPM"
fi

# ---- generate per-package configs ------------------------------------------
# Paths: deb uses /usr/lib/<triplet>/..., rpm uses /usr/lib64/... (Fedora/
# openSUSE convention). Both ship the CLI to /usr/bin.
make_yaml() {
    kind="$1"   # deb | rpm
    modules_dir="$2"
    file="$3"
    {
        echo "name: voicegarden-spd"
        echo "arch: $( [ "$kind" = deb ] && echo "$DEB_ARCH" || echo "$RPM_ARCH" )"
        echo "platform: linux"
        echo "version: $VERSION"
        echo "section: sound"
        echo "priority: optional"
        echo "maintainer: vivafrogboy (local-only fork of VoiceGarden-SPD by will wade)"
        echo "vendor: VoiceGarden-SPD local-only fork"
        echo "homepage: https://github.com/vivafrogboy/VoiceGarden-SPD-LocalOnly"
        echo "license: MIT"
        echo "description: |"
        echo "  Speech-dispatcher output module exposing local sherpa-onnx voices"
        echo "  (Kokoro, Piper, Matcha, MMS) to every speechd client — Orca,"
        echo "  Firefox, Okular, Qt apps, spd-say. Local-only build: no cloud"
        echo "  engines, and the module sandboxes itself with no network access."
        if [ "$kind" = deb ]; then
            echo "depends:"
            echo "  - speech-dispatcher"
            echo "recommends:"
            echo "  - sound-icons"
        else
            echo "depends:"
            echo "  - speech-dispatcher"
        fi
        echo "contents:"
        echo "  - src: $BIN_DIR/sd_voicegarden-spd"
        echo "    dst: $modules_dir/sd_voicegarden-spd"
        echo "  - src: $BIN_DIR/voicegarden-spd"
        echo "    dst: /usr/bin/voicegarden-spd"
        echo "  - src: $CONF"
        echo "    dst: /etc/speech-dispatcher/modules/voicegarden-spd.conf"
        echo "    type: config|noreplace"
        # Licence notices: our MIT licence plus every statically linked
        # third-party component (packaging/licenses/THIRD_PARTY_LICENSES.txt).
        # (nfpm's "license" type marks %license in the rpm; the deb
        # packager skips that type, so the deb gets plain files.)
        if [ "$kind" = deb ]; then
            lic_dir="/usr/share/doc/voicegarden-spd"; lic_type=""
        else
            lic_dir="/usr/share/licenses/voicegarden-spd"; lic_type="license"
        fi
        for f in "$LICENSE_FILE" "$NOTICES_FILE"; do
            echo "  - src: $f"
            echo "    dst: $lic_dir/$(basename "$f")"
            if [ -n "$lic_type" ]; then echo "    type: $lic_type"; fi
        done
    } > "$file"
}

make_yaml deb "/usr/lib/$TRIPLET/speech-dispatcher-modules" "$OUT_DIR/nfpm-deb.yaml"
make_yaml rpm "/usr/lib64/speech-dispatcher-modules" "$OUT_DIR/nfpm-rpm.yaml"

"$NFPM" pkg -f "$OUT_DIR/nfpm-deb.yaml" -p deb -t "$OUT_DIR/voicegarden-spd_${VERSION}_${DEB_ARCH}.deb"
"$NFPM" pkg -f "$OUT_DIR/nfpm-rpm.yaml" -p rpm -t "$OUT_DIR/voicegarden-spd-${VERSION}.${RPM_ARCH}.rpm"

echo "built:"
ls -la "$OUT_DIR"/*.deb "$OUT_DIR"/*.rpm
