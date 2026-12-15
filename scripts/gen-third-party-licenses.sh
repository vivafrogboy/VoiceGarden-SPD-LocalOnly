#!/bin/sh
# Regenerate packaging/licenses/THIRD_PARTY_LICENSES.txt: the licence
# notices for everything compiled into the binaries. Run after changing
# Cargo.lock or the pinned sherpa-onnx version, and commit the result.
#
# Needs cargo-about (https://github.com/EmbarkStudios/cargo-about):
#   cargo install cargo-about --locked --features cli
#
# The native-library texts in packaging/licenses/native/ were copied from
# each project's repository (see the table below); refresh them by hand
# when scripts/fetch-sherpa-libs.sh moves to a new sherpa-onnx release.
set -eu
cd "$(dirname "$0")/.."
OUT=packaging/licenses/THIRD_PARTY_LICENSES.txt
N=packaging/licenses/native

section() { # title, source, file
    printf '\n========================================================================\n%s\n%s\n========================================================================\n\n' "$1" "$2"
    cat "$3"
}

{
cat <<'HEAD'
Third-party licences for voicegarden-spd (local-only fork)
==========================================================

voicegarden-spd itself is MIT-licensed (see LICENSE). The binaries also
contain the components below. Their licence texts follow, then the Rust
crates.

Native libraries, statically linked from the prebuilt sherpa-onnx 2.0.1
archive (scripts/fetch-sherpa-libs.sh):

  sherpa-onnx 2.0.1          Apache-2.0    https://github.com/k2-fsa/sherpa-onnx
  ONNX Runtime 1.28.2        MIT (+ its third-party notices)
                                           https://github.com/microsoft/onnxruntime
  simple-sentencepiece 0.7   Apache-2.0    https://github.com/pkufool/simple-sentencepiece
  kaldi-native-fbank         Apache-2.0    https://github.com/csukuangfj/kaldi-native-fbank
  kaldi-decoder              Apache-2.0    https://github.com/k2-fsa/kaldi-decoder
  kaldifst                   Apache-2.0    https://github.com/k2-fsa/kaldifst
  OpenFst                    Apache-2.0    https://github.com/csukuangfj/openfst
  KISS FFT                   BSD-3-Clause  https://github.com/mborgerding/kissfft
  PortAudio                  MIT-style     https://github.com/PortAudio/portaudio
  utf8proc                   MIT-style     https://github.com/JuliaStrings/utf8proc

Compiled from source (crates/voicegarden-spd/vendor/):

  speech-dispatcher 0.12.1 module protocol (module_process.c,
  module_readline.c, spd_module_main.h)  BSD-2-Clause
                                           https://github.com/brailcom/speechd

The Apache-2.0 components share one licence text (sherpa-onnx section);
kaldifst's copy adds a legal notice and is included separately.
HEAD
section "sherpa-onnx (Apache License 2.0; the same text covers simple-sentencepiece, kaldi-native-fbank and kaldi-decoder)" "https://github.com/k2-fsa/sherpa-onnx" "$N/sherpa-onnx.txt"
section "kaldifst (Apache License 2.0 with legal notice)" "https://github.com/k2-fsa/kaldifst" "$N/kaldifst.txt"
section "OpenFst" "https://github.com/csukuangfj/openfst" "$N/openfst.txt"
section "ONNX Runtime" "https://github.com/microsoft/onnxruntime" "$N/onnxruntime.txt"
section "ONNX Runtime third-party notices" "https://github.com/microsoft/onnxruntime/blob/v1.28.2/ThirdPartyNotices.txt" "$N/onnxruntime-notices.txt"
section "KISS FFT" "https://github.com/mborgerding/kissfft" "$N/kissfft.txt"
section "KISS FFT: BSD-3-Clause text" "https://github.com/mborgerding/kissfft/blob/master/LICENSES/BSD-3-Clause" "$N/kissfft-bsd3.txt"
section "PortAudio" "https://github.com/PortAudio/portaudio" "$N/portaudio.txt"
section "utf8proc" "https://github.com/JuliaStrings/utf8proc" "$N/utf8proc.txt"
section "speech-dispatcher module protocol sources" "https://github.com/brailcom/speechd" "$N/speechd-module-protocol.txt"
printf '\n\n'
cargo about generate --locked -c packaging/licenses/about.toml packaging/licenses/about.hbs
} > "$OUT"
echo "wrote $OUT ($(wc -l < "$OUT") lines)"
