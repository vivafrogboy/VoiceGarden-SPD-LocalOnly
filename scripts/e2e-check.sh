#!/bin/sh
# End-to-end synthesis check for a VoiceGarden-SPD install.
#
# Drives the same rust-tts-wrapper synthesis path the speech-dispatcher
# module runs and reports PASS/FAIL per check:
#
#   1. every installed local sherpa-onnx model (bytes of PCM produced)
#   2. the speech-dispatcher daemon view, when a daemon is running
#
# Local-only build: there are no cloud engines to check.
#
# Usage:
#   scripts/e2e-check.sh [--text "sentence"] [--runs N]
#
# Env:
#   VGSPD_BIN            voicegarden-spd binary (default: on PATH, then
#                       ./target/release/voicegarden-spd)
#
# Exits non-zero when any attempted check fails.

set -u

TEXT="The quick brown fox jumps over the lazy dog."
RUNS=1

while [ $# -gt 0 ]; do
    case "$1" in
        --text) TEXT=${2-}; shift 2 ;;
        --runs) RUNS=${2-}; shift 2 ;;
        *) echo "unknown option: $1" >&2; exit 2 ;;
    esac
done

# --- locate the CLI ---------------------------------------------------------
VG="${VGSPD_BIN:-}"
if [ -z "$VG" ]; then
    if command -v voicegarden-spd >/dev/null 2>&1; then
        VG=$(command -v voicegarden-spd)
    elif [ -x "./target/release/voicegarden-spd" ]; then
        VG="./target/release/voicegarden-spd"
    else
        echo "FAIL: voicegarden-spd not found — set VGSPD_BIN, install it, or build with cargo" >&2
        exit 1
    fi
fi

PASS=0
FAIL=0

result() { # result PASS|SKIP|FAIL label [detail]
    printf '  [%s] %s%s\n' "$1" "$2" "${3+: $3}"
    case "$1" in
        PASS) PASS=$((PASS + 1)) ;;
        FAIL) FAIL=$((FAIL + 1)) ;;
    esac
}

# bench one voice; PASS when it reports a positive byte count.
check_voice() { # check_voice label voice text
    out=$("$VG" bench "$2" "$3" "$RUNS" 2>&1)
    status=$?
    bytes=$(printf '%s\n' "$out" | sed -n 's/.*(\([0-9][0-9]*\) bytes).*/\1/p' | head -1)
    if [ "$status" -eq 0 ] && [ -n "$bytes" ] && [ "$bytes" -gt 0 ]; then
        result PASS "$1" "$bytes bytes"
    else
        result FAIL "$1" "$(printf '%s' "$out" | head -1)"
    fi
}

# First field of a `voice search` data row (local voices contain '#').
first_voice() { # first_voice search-args...
    "$VG" voice search "$@" 2>/dev/null | awk 'NR>1 && $1 != "" && $1 !~ /^→/ {print $1; exit}'
}

echo "VoiceGarden-SPD e2e check — $VG ($($VG --version 2>/dev/null || echo unknown))"
echo

# --- 1. local models --------------------------------------------------------
echo "local sherpa-onnx models:"
locals=$("$VG" voice search --source local 2>/dev/null | awk 'NR>1 && $1 ~ /#/ {print $1}')
if [ -z "$locals" ]; then
    result SKIP "no local models installed (see voicegarden-spd model find)"
else
    for v in $locals; do
        check_voice "model $v" "$v" "$TEXT"
    done
fi
echo

# --- 2. daemon view (best effort) --------------------------------------------
if command -v spd-say >/dev/null 2>&1 && command -v timeout >/dev/null 2>&1; then
    echo "speech-dispatcher daemon:"
    if daemon_voices=$(timeout 10 spd-say -o voicegarden-spd -L 2>/dev/null | awk 'NR>1' | wc -l) \
        && [ "$daemon_voices" -gt 0 ] 2>/dev/null; then
        result PASS "daemon voice list" "$daemon_voices voices via spd-say"
    else
        result SKIP "daemon voice list" "no running daemon answering for this module"
    fi
    echo
fi

echo "--------------------------------------------------"
echo "$PASS passed, $FAIL failed"
[ "$FAIL" -eq 0 ] || exit 1
