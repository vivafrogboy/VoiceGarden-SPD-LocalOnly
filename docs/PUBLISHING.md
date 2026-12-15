# Publishing VoiceGarden-SPD

## GitHub Releases (primary, automated)

Tags drive everything (`.github/workflows/release.yml`):

```bash
$EDITOR Cargo.toml              # bump [workspace.package] version
git commit -am "chore: release vX.Y.Z"
git tag vX.Y.Z && git push --tags
```

Per release, for **x86_64 and aarch64**:
- tarball (module + CLI + sample config)
- `.deb` and `.rpm` with **no install/remove scriptlets** (speech-dispatcher
  auto-detects the module; nothing runs as root at install time)
- `SHA256SUMS` for every artifact
- a signed build-provenance attestation for every artifact; check one with
  `gh attestation verify <file> -R vivafrogboy/VoiceGarden-SPD-LocalOnly`

The build verifies its downloaded inputs first: the prebuilt sherpa-onnx /
ONNX Runtime static libraries (`scripts/fetch-sherpa-libs.sh`) and the nfpm
packager (`packaging/build-packages.sh`) are checked against pinned sha256
hashes, `cargo build --locked` uses exactly what `Cargo.lock` records, and
every third-party GitHub Action is pinned to a commit SHA. When bumping any
of these, update the pinned hash or SHA in the same commit.

A package smoke job installs the freshly built `.deb` on a clean runner
and speaks a real Piper model through a real speech-dispatcher before
the release publishes.

## AUR

The upstream AUR packages install the upstream (cloud-capable) release
and are not maintained in this local-only fork.

## Not packaged here (and why)

- **Flathub** — the module must live outside any sandbox where the
  speech-dispatcher daemon can exec it; only the planned GTK config app
  is Flatpak-able.
- **crates.io** — the deliverable is binaries + distro packages, not a
  library; it also depends on patched copies in `third_party/`
  (see `third_party/PATCHES.md`), which crates.io would not accept.
- **Debian/Fedora official repos** — worth doing once the project has a
  track record; the .deb/.rpm here are structured to be diff-friendly
  toward that, though distros would want the two `third_party/`
  patches upstreamed or expressed as distro patches first.

## Licence notices

Every package and tarball ships `LICENSE` and
`packaging/licenses/THIRD_PARTY_LICENSES.txt`. Regenerate the notices file
with `scripts/gen-third-party-licenses.sh` (needs `cargo-about`) whenever
`Cargo.lock` or the pinned sherpa-onnx version changes, and commit it.
