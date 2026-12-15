# Vendored dependencies

Two upstream crates are copied here so this fork can build **without any
HTTP client library**. Each was first committed unmodified (commit
"Vendor rust-tts-wrapper v1.21.0 and sherpa-onnx-sys 2.0.1 unmodified"),
so `git diff <that commit> -- third_party/` shows exactly what changed.

| Crate | Version | Source | Licence |
|---|---|---|---|
| `rust-tts-wrapper` | 1.21.0 (tag `v1.21.0`, commit `01c7df9`) | https://github.com/AACTools/rust-tts-wrapper | MIT |
| `sherpa-onnx-sys` | 2.0.1 | crates.io | Apache-2.0 |

Each keeps its own `LICENSE` file.

## rust-tts-wrapper

- `ureq` removed from every feature list and from `[dependencies]`.
- `src/local_models.rs`: the download function (`get_range_with`) now
  always returns an error ("network downloads are disabled in this
  local-only build"); the ureq agent helper is gone. This fork never
  calls the installer anyway (`voicegarden-spd model install` prints
  commands and verifies a file you downloaded yourself).
- `build.rs` / `Cargo.toml`: the `cbindgen` C-header step and build
  dependency removed; `crate-type` is `lib` only (no C ABI library).
- `[[example]]` entries removed; examples, tests and benches are not
  vendored (`autoexamples/autotests/autobenches = false`).

Only the `sherpaonnx` feature is used (no `cloud`). Other features
(`phonon`, `qwen3-local`, ...) are untested in this copy.

## sherpa-onnx-sys

- `[build-dependencies.ureq]` removed.
- `build.rs`: the branch that downloaded the prebuilt sherpa-onnx /
  ONNX Runtime archive now stops with an error. Provide the archive with
  `export SHERPA_ONNX_ARCHIVE_DIR="$(scripts/fetch-sherpa-libs.sh)"`,
  which checks it against a pinned sha256.

It is wired in through `[patch.crates-io]` in the root `Cargo.toml`, so
the `sherpa-onnx = "=2.0.1"` crate from crates.io links against it.

## Updating

1. Copy the new upstream release in unmodified and commit that alone.
2. Re-apply the changes above, then check:
   `cargo tree -i ureq` must report no match and `Cargo.lock` must not
   contain `ureq`, `rustls` or `reqwest`.
3. Update the version table above and `scripts/fetch-sherpa-libs.sh`.
