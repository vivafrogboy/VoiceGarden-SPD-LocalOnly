# VoiceGarden-SPD (local-only fork)

> A [speech-dispatcher](https://freebsoft.org/speechd) output module that connects **local sherpa-onnx voices** (Kokoro, Piper, Matcha, MMS, VITS) to every Linux application that speaks SSIP — Orca, Firefox, Okular, Foliate, Qt apps, Chromium, and anything using `libspeechd` or `spd-say`.

> **Personal fork, built with AI.** This fork was written with Claude (an AI assistant) for one person's use. It has been tested on Fedora 45 only. There is no support, and no guarantee that it is secure or correct (see the MIT [LICENSE](LICENSE)). For support, use the original project.

This is a local-only fork of [openassistive/VoiceGarden-SPD](https://github.com/openassistive/VoiceGarden-SPD) by will wade. Speech never leaves the machine:

- Only local sherpa-onnx voices are built in; there are no online voice services.
- **Network access is blocked by the kernel**: a seccomp filter makes every non-`AF_UNIX` socket (and io_uring) fail for the module and the CLI; the process refuses to start without it.
- **Landlock** limits the module to writing inside its model directories (where a generated `lexicon.txt` lands) and `/dev/null`, and denies TCP and abstract Unix sockets (kernels with Landlock ABI 4/6+; best effort on older kernels).
- The program contains no HTTP client. `model install` and `lexicon install` print download commands with pinned sha256 checksums; `model install --archive` installs only a file whose checksum matches.
- Debug logs record only the length of spoken text, never the text.
- The packages run no install scripts.
- Releases are built by GitHub Actions pinned to commit SHAs, with `cargo build --locked`, checksum-verified native libraries, `SHA256SUMS` and a signed build-provenance attestation.

Check it yourself on a running system:

```bash
grep Seccomp /proc/$(pgrep -f sd_voicegarden-spd)/status   # Seccomp: 2 (filter active)
voicegarden-spd doctor                                     # [ok] network sandbox: ...
```

## What you get

- **Offline neural voices** — any sherpa-onnx model (Kokoro, Piper, Matcha, MMS, Supertonic, …) installed under `ModelsDir` appears as a system voice
- **Local speech runs on rust-tts-wrapper's sherpa-onnx engine**: SpeechMarkdown, per-sentence streaming, and word timings for index marks. sherpa-onnx 2.x dropped the espeak phonemizer, so espeak-orphaned models phonemize through [voicegarden-lexicons](https://github.com/AACTools/voicegarden-lexicons) bundles (see below)
- **Streaming audio** — sherpa-onnx models stream sentence batches as each sentence finishes synthesising
- **Word highlighting** — `<mark>` index marks (including speechd's own `__spd_N` pause marks) are reported in sync with playback, using progressively-anchored timing estimates
- **Stop/pause/resume** — STOP lands within ~`ChunkMs` of audio; PAUSE aborts and speechd re-speaks from the pause mark on resume (same behaviour as stock modules)
- **Failures are reported, never silent** — an utterance the engine can't synthesise (or that yields no audio) reaches speech-dispatcher as `301 ERROR CANT SPEAK`
- **Accessibility modes** — punctuation announcement (`some`/`most`/`all`), spelling mode, and capital-letter recognition (applied as text preprocessing)
- **Sound icons** — `SOUND_ICON` messages play the named file from `SoundIconFolder`, falling back to speaking the icon name

## Install

**Requires speech-dispatcher 0.12+** (Debian 13+, Ubuntu 25.04+, Fedora 41+, Arch, openSUSE Tumbleweed). On older releases the module loads but speech cannot play — `voicegarden-spd doctor` explains if you hit this.

Use a release package you have checked, or build from source.

### Release packages

Each release of this fork publishes, for x86_64 and aarch64, a tarball, a `.deb`, an `.rpm`, `SHA256SUMS`, and a signed build-provenance attestation. Check before installing:

```bash
sha256sum -c --ignore-missing SHA256SUMS
gh attestation verify voicegarden-spd-*.rpm -R vivafrogboy/VoiceGarden-SPD-LocalOnly   # optional, needs the gh CLI
sudo dnf install ./voicegarden-spd-*.x86_64.rpm      # Fedora / openSUSE
sudo apt install ./voicegarden-spd_*_amd64.deb       # Debian / Ubuntu
```

The packages install the module into speech-dispatcher's system module directory, where the daemon auto-detects it, and run **no install scripts**. If your `/etc/speech-dispatcher/speechd.conf` registers modules with explicit `AddModule` lines (auto-detection is then off), add ours yourself:

```
AddModule "voicegarden-spd" "sd_voicegarden-spd" "voicegarden-spd.conf"
```

Fedora's `speechd.conf` has such a line (`AddModule "espeak-ng" ...`), so on Fedora add ours below it. Then restart speech-dispatcher (`pkill -u "$USER" speech-dispatch`; it starts again when an app next speaks) and run `spd-say -O` to check that `voicegarden-spd` is listed.

### User-local (no root)

From a release tarball or a source build:

```bash
./voicegarden-spd install          # or ./target/release/voicegarden-spd install
```

Installs to `~/.local/libexec/speech-dispatcher-modules/sd_voicegarden-spd` and writes `~/.config/speech-dispatcher/modules/voicegarden-spd.conf`. speech-dispatcher **auto-detects** the module from its user module directory, so nothing is written to your `speechd.conf` unless it already lists other modules with `AddModule` lines. The daemon is restarted automatically (`--no-restart` to skip).

### From source

Requires a C compiler (vendored protocol sources) and Rust ≥ 1.75. Fetch the prebuilt sherpa-onnx libraries through the checksum-verifying script, so the build never uses an unchecked download:

```bash
git clone https://github.com/vivafrogboy/VoiceGarden-SPD-LocalOnly
cd VoiceGarden-SPD-LocalOnly
export SHERPA_ONNX_ARCHIVE_DIR="$(scripts/fetch-sherpa-libs.sh)"
cargo build --release --locked
./target/release/voicegarden-spd install           # installs + registers user-locally
```

## Getting a voice (Kokoro)

Nothing in this fork downloads models for you. `model install` prints the exact commands, including the registry's sha256:

```bash
voicegarden-spd model install kokoro-en-v0_19
# prints:
#   curl -fL -o kokoro-en-v0_19.tar.bz2 '<registry URL>'
#   echo '<sha256>  kokoro-en-v0_19.tar.bz2' | sha256sum -c -
#   voicegarden-spd model install kokoro-en-v0_19 --archive kokoro-en-v0_19.tar.bz2
```

`--archive` installs only when the file's sha256 matches the registry. English Kokoro v0.19 and Piper models also need the `eng-US` lexicon bundle; `voicegarden-spd lexicon install` prints the pinned, checksummed download for it. Then:

```bash
pkill -u "$USER" speech-dispatch
spd-say -o voicegarden-spd -y 'kokoro-en-v0_19#0' "Hello from a local voice"
```

## Using it in Firefox

Firefox lists only the voices of speech-dispatcher's **default** module, and only when it starts. Make VoiceGarden the default in `/etc/speech-dispatcher/speechd.conf` (Fedora ships the line commented out):

```
DefaultModule voicegarden-spd
```

Restart speech-dispatcher, then quit and reopen Firefox. In Reader View (Ctrl+Alt+R), click the headphones button and pick a voice; each Kokoro voice shows with its name, e.g. "English (en-US-x-bella)".

## Management CLI

`voicegarden-spd` configures and manages everything without a GUI. It has no network access.

```bash
voicegarden-spd status                    # installation + voice inventory
voicegarden-spd doctor                    # diagnose a broken setup (includes the sandbox check)
voicegarden-spd install [--models-dir DIR] [--no-restart]
voicegarden-spd uninstall [--no-restart]
voicegarden-spd bench <voice> [text] [N]  # cold/warm synthesis timings
voicegarden-spd migrate-models            # move legacy model dirs to the primary path
voicegarden-spd model install <id> [--archive FILE]   # verified offline install
voicegarden-spd lexicon install           # print pinned lexicon download commands
voicegarden-spd clone create <name> …     # clone a voice from a reference clip
```

### Cloned voices

Clone a voice from a reference clip with a zero-shot model — the Linux counterpart of VoiceGarden-AVSynth's Cloning view, via the CLI:

```bash
voicegarden-spd model install kyutai-en-pocket-tts-int8 --archive <file>   # pocket: English, no transcript needed
voicegarden-spd clone create alice \
    --model kyutai-en-pocket-tts-int8 \
    --reference ~/clips/alice-reference.wav
spd-say -o voicegarden-spd -y clone-alice#0 "Hello from my cloned voice."
```

Clones are saved in `~/.config/voicegarden-spd/clones.json` and appear in every speech-dispatcher client as `clone-<name>#0` (restart the daemon to pick up new ones). Two model families:

- **pocket** (`kyutai-en-pocket-tts-int8`, ~94 MB) — English, `referenceAudio` only
- **zipvoice** (`zipvoice-zh_en-emilia-distill-int8`, multilingual zh+en) — requires the clip's **exact transcript** via `--text`, and the `vocos_24khz.onnx` vocoder in the models root (`model install` tells you where to put it)

```bash
voicegarden-spd clone list               # saved clones + references
voicegarden-spd clone test alice "text"  # hear it without speechd
voicegarden-spd clone remove alice
```

Reference clips are 16-bit mono PCM wavs, ~5–20 s of continuous speech (a consent phrase works well and doubles as the transcript). Transcribe one with any whisper variant if the transcript is required.

### Voice search

```bash
voicegarden-spd voice search --quality high
voicegarden-spd voice search kokoro --lang en
voicegarden-spd voice search --multilingual
voicegarden-spd voice search kokoro --json            # machine-readable
voicegarden-spd voice info 'kokoro-en-v0_19#0'        # full detail
voicegarden-spd voice test 'kokoro-en-v0_19#0' "Hello"  # hear it (no speechd)
```

Filters: `--lang` (base `en` matches `en-US`), `--gender`, `--quality`, `--multilingual`, plus free-text terms. Quality/gender/multilingual come from the sherpa registry.

### Model registry

```bash
voicegarden-spd model find --lang nl --quality high     # all 1300+ models, incl. not-installed
voicegarden-spd model find kokoro --multilingual        # ● marks installed; sizes + licences
```

`model find` prints each match's download URL and warns about **fp16 archives** (they abort in the CPU ONNX runtime this build links). `model install <id>` prints the download + sha256 check; `model install <id> --archive FILE` installs a verified archive offline.

### Voices

**Local (sherpa-onnx).** Models live in `~/.local/share/voicegarden/sherpa-onnx-models/<model-id>/` — one directory per model. The legacy rust-tts-wrapper layout (`~/.rust-tts-wrapper/sherpaonnx`) is still scanned as a fallback so existing installs keep working, and `voicegarden-spd migrate-models` moves them over. Each model × speaker becomes a voice named `<model-id>#<speaker>`, e.g. `kokoro-en-v0_19#1`. For multi-speaker models the voice list also gives each speaker its own language tag with the speaker's name as a private-use suffix, e.g. `en-US-x-bella` or `en-GB-x-george` (numbered `x-s12` when the model has no names), so apps that label voices only by language, such as Firefox's Read aloud on Linux, still show which voice is which. Voice selection by language is unchanged.

**Lexicon bundles (required for piper/matcha/kokoro models).** sherpa-onnx 2.x removed the espeak phonemizer, so espeak-orphaned models phonemize through [voicegarden-lexicons](https://github.com/AACTools/voicegarden-lexicons) bundles: English models get a lexicon generated from the `eng-US` bundle (gruut lexicon + p2p pairs), and other languages are handled through the engine's `lexiconCompat` conversion of their language bundle (`nld` for Dutch, `deu` for German, …). `lexicon install` prints the download commands for everything your installed models need, pinned to one release tag with a sha256 check where one is recorded:

```bash
voicegarden-spd lexicon install     # prints commands that fill ~/.voicegarden/lexicons/
voicegarden-spd lexicon list        # what's needed / cached
```

Models shipping their own `lexicon.txt` (MMS, coqui) don't need it; `voicegarden-spd doctor` points at this command when a model fails for lack of a lexicon.

Select a voice:

```bash
spd-say -o voicegarden-spd -y 'kokoro-en-v0_19#1' -l en "Local neural voice"
```

## Architecture

```
Orca / Firefox / Okular / Qt apps / spd-say
        │ SSIP
  speech-dispatcher (unmodified)
        │ module protocol (stdin/stdout)
  sd_voicegarden-spd        ← this repo
        │ rust-tts-wrapper (Rust API, no C ABI)
        └─ sherpa-onnx (local models, PCM16 direct)
        │
   [seccomp: no network sockets · Landlock: read-only except model dirs]
        │
        └─ PCM16 chunks + index marks → server speak queue (HDLC-escaped)
```

The speech-dispatcher module-protocol sources (`module_process.c`, `module_readline.c`, BSD-2-Clause) are vendored under `vendor/` and compiled in — no `libspeechd-dev` needed at build time, and the build works on any distro regardless of its speech-dispatcher version. We provide the `module_*` callbacks in Rust. Audio is routed through the speech-dispatcher server, so output-device selection, mixing, volume and pause all work exactly like stock modules.

## Configuration

See [`config/voicegarden-spd.conf`](config/voicegarden-spd.conf): `ModelsDir`, `DefaultVoice`, `ChunkMs`, `NumThreads`, `SoundIconFolder`.

## Licences

**Code.** MIT (see [LICENSE](LICENSE)). The speech-dispatcher module-protocol translation units are vendored under `vendor/` under their upstream licences (see [`vendor/LICENSE.md`](crates/voicegarden-spd/vendor/LICENSE.md)). Patched copies of rust-tts-wrapper (MIT) and sherpa-onnx-sys (Apache-2.0) are in `third_party/` with their own licence files (changes listed in [`third_party/PATCHES.md`](third_party/PATCHES.md)). The binaries also contain sherpa-onnx, ONNX Runtime and other libraries; their licence notices, and those of every Rust crate compiled in, are in [`packaging/licenses/THIRD_PARTY_LICENSES.txt`](packaging/licenses/THIRD_PARTY_LICENSES.txt), which every package and tarball ships (`/usr/share/licenses/voicegarden-spd/` in the RPM, `/usr/share/doc/voicegarden-spd/` in the .deb).

**Sherpa-onnx models.** Model licences vary per model and are tracked in the [sherpa-onnx-tts-models](https://github.com/AACTools/sherpa-onnx-tts-models) registry (`license` / `license_url` on every entry; surfaced through rust-tts-wrapper's `SherpaModelInfo`). Common families: Piper voices are mostly MIT/Apache-2.0 (per-voice training datasets may carry additional terms), Kokoro is Apache-2.0, MMS models are CC-BY-NC 4.0 (**non-commercial**), Matcha examples are mostly MIT. Users are responsible for checking a model's licence before use — `voicegarden-spd model find` output and the model registry are the source of truth.

## Performance

Engine instances — and for sherpa-onnx, the loaded ONNX model — are cached for the module's lifetime. Only the **first utterance per model** pays the cold-start cost (model load + first inference); every subsequent utterance through the same voice is warm.

Measure it yourself:

```bash
voicegarden-spd bench piper-nl_BE-rdh-low#0 "The quick brown fox jumps over the lazy dog." 5
```

CI runs the same bench on every push (informational; see the smoke job log). With `LOGLEVEL` set to 4+ in `speechd.conf`, the module logs the engine, voice and **length** of each utterance — never its text.

## Development

```bash
export SHERPA_ONNX_ARCHIVE_DIR="$(scripts/fetch-sherpa-libs.sh)"   # verified native libs
cargo test --locked # unit tests (incl. the seccomp/Landlock sandbox) + fake-server protocol suite
cargo clippy --all-targets --locked -- -D warnings
cargo fmt --all
```

CI (`.github/workflows/ci.yml`): rustfmt + clippy + tests, plus a **real-speechd smoke job** that registers the freshly built module with a real speech-dispatcher + PulseAudio null sink on the runner, checks LIST VOICES with a stub model, and synthesises a real Piper model end-to-end through `spd-say`, then checks that the running module carries a seccomp filter.

### End-to-end check

`scripts/e2e-check.sh` synthesises through every installed local model and reports PASS/FAIL with byte counts, plus the daemon view when speech-dispatcher is running.

### Verified against

- speech-dispatcher 0.12.1 (Debian): `spd-say -L`, wait-mode synthesis, mid-utterance STOP, PAUSE/RESUME round-trip, index-mark notifications to a raw SSIP client (verified upstream)
- Protocol conformance suite (`tests/fake_server.rs`): spawns the real binary and drives the actual `libspeechd_module` protocol code without a daemon

### Releases

Tags drive releases (`.github/workflows/release.yml`): the tag must match the workspace version in `Cargo.toml`; each release publishes, for x86_64 and aarch64, a tarball + `.deb` + `.rpm`, plus `SHA256SUMS` and a signed build-provenance attestation. A package smoke job installs the freshly built `.deb` on a clean runner and synthesises through a real speech-dispatcher before anything publishes. See [`docs/PUBLISHING.md`](docs/PUBLISHING.md) for the release process and the pinned build inputs.

To release: bump `[workspace.package] version` in `Cargo.toml`, push it to `main`, then publish a GitHub release whose new tag is `v` plus that version (for example `v0.5.3`) on `main`.

## Known limitations

- **Local sherpa-onnx models stream per sentence batch** (first sentence's audio starts playing while later sentences synthesise); a *single-sentence* utterance still completes synthesis before its audio flows — inherent to sentence-batched generation.
- **Estimated word timings** fire progressively, anchored to delivered audio — accurate pacing, but the estimate itself assumes ~150 wpm, so word positions can drift within a sentence on unusually fast/slow voices.
- If a sherpa model directory matches a registry id but its files fail to load inside the C++ runtime (incomplete download, corrupt archive, or an unsupported variant such as fp16), every utterance through it fails with `301 ERROR CANT SPEAK` (visible in the daemon log) — **re-running does not help**; it fails deterministically until the model is fixed or removed. `voicegarden-spd doctor` validates every installed model (load + synthesis, crash-isolated) and tells you exactly which one is broken; `model find` flags fp16 archives before you download them.
- Punctuation/spelling/capital expansions are English wordings ("comma", "period"); localisation would need per-language tables.
- The sandbox is Linux-only and supports x86_64 and aarch64; on other architectures the module refuses to start. Landlock needs kernel 5.13+ (TCP rules 6.7+, socket/signal scoping 6.12+); older kernels get the seccomp network block only.
