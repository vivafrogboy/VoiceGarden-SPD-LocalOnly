//! Phonetic lexicon bundle provisioning from the
//! [voicegarden-lexicons](https://github.com/AACTools/voicegarden-lexicons)
//! releases.
//!
//! sherpa-onnx 2.x removed the espeak phonemizer, so espeak-orphaned
//! models (piper, matcha-en, kokoro-en) phonemize through lexicons:
//! English via a generated lexicon (which needs the `eng-US` bundle's
//! gruut lexicon + p2p pairs) and other languages via the
//! `lexiconCompat` conversion of their language bundle. Bundles live
//! under `~/.voicegarden/lexicons/<key>/` — the same location
//! rust-tts-wrapper discovers them in.
//!
//! Local-only build: neither the module nor this CLI fetches anything.
//! `lexicon install` prints download commands pinned to one release tag
//! (not "latest"), with a sha256 check where one is known.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Subcommand;
use voicegarden_spd::config::ModuleConfig;
use voicegarden_spd::voices::{merged_voices, Source};

/// Pinned release of the lexicon bundles (never "latest").
const BUNDLE_BASE: &str =
    "https://github.com/AACTools/voicegarden-lexicons/releases/download/v0.7.0";

/// sha256 of bundles verified for the pinned release (recorded
/// 2026-12-15). Bundles not listed here have no recorded checksum.
const KNOWN_SHA256: &[(&str, &str)] = &[(
    "eng-US",
    "39a8bb89b073fc2ce6c232431cc61cfb04ff61a65f3038b0f3ae0b0fbc172739",
)];

#[derive(Subcommand)]
pub enum LexiconCmd {
    /// Show which bundles the installed models need, and what is cached
    List,
    /// Print commands to download + verify the bundles the installed models need
    Install {
        /// Install only these bundle keys (default: everything the
        /// installed models need, plus eng-US)
        keys: Vec<String>,
    },
}

/// The voicegarden lexicon cache dir, mirroring rust-tts-wrapper's
/// resolution (`VOICEGARDEN_LEXICON_DIR`, else `~/.voicegarden/lexicons`).
fn cache_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("VOICEGARDEN_LEXICON_DIR") {
        return PathBuf::from(dir);
    }
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map_or_else(|| PathBuf::from(".voicegarden-lexicons"), PathBuf::from);
    home.join(".voicegarden").join("lexicons")
}

/// Bundle keys the installed local models need, with the model ids that
/// need them. `eng-US` is always included — English models generate
/// their lexicon from it. Models whose language has no published bundle
/// are reported separately.
fn needed_bundles(cfg: &ModuleConfig) -> (BTreeMap<String, Vec<String>>, Vec<String>) {
    // The wrapper's model registry, in the shape its language-bundle
    // resolver expects.
    let registry = rust_tts_wrapper::sherpaonnx_engine::SherpaOnnxEngine::new("{}");
    let models = registry.available_models();
    let mut bundles: BTreeMap<String, Vec<String>> = BTreeMap::new();
    bundles.entry("eng-US".into()).or_default();
    let mut no_bundle: Vec<String> = Vec::new();
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for v in merged_voices(cfg) {
        if v.source() != Source::Local {
            continue;
        }
        let id = v.spd_name.split('#').next().unwrap_or_default();
        if !seen.insert(id.to_string()) {
            continue;
        }
        let Some(info) = models.get(id) else { continue };
        match rust_tts_wrapper::sherpa_lang::default_bundle_for_model(info) {
            Some(bundle) => bundles
                .entry(bundle.key.to_string())
                .or_default()
                .push(id.to_string()),
            None => no_bundle.push(id.to_string()),
        }
    }
    (bundles, no_bundle)
}

/// A bundle counts as cached when its lexicon.txt is present (the flat
/// and expanded layouts both put it at `<key>/lexicon.txt`).
fn bundle_cached(key: &str) -> bool {
    cache_dir().join(key).join("lexicon.txt").is_file()
}

pub fn run(cmd: LexiconCmd, cfg: &ModuleConfig) -> ExitCode {
    match cmd {
        LexiconCmd::List => list(cfg),
        LexiconCmd::Install { keys } => install(keys, cfg),
    }
}

fn list(cfg: &ModuleConfig) -> ExitCode {
    let (bundles, no_bundle) = needed_bundles(cfg);
    if bundles.is_empty() || (bundles.len() == 1 && bundles.contains_key("eng-US")) {
        println!("no installed models need language bundles");
    }
    for (key, models) in &bundles {
        let status = if bundle_cached(key) {
            "cached"
        } else {
            "not cached"
        };
        println!("  {key:<10} {status:<11} for: {}", models.join(", "));
    }
    if !no_bundle.is_empty() {
        println!();
        println!("  no language bundle (phonemization must come from the model's");
        println!("  own assets — `voicegarden-spd doctor` checks each model):");
        for id in &no_bundle {
            println!("    {id}");
        }
    }
    if no_bundle.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn install(requested: Vec<String>, cfg: &ModuleConfig) -> ExitCode {
    let (bundles, no_bundle) = needed_bundles(cfg);
    let explicit = !requested.is_empty();
    let todo: Vec<String> = if explicit {
        requested
    } else {
        bundles
            .keys()
            .filter(|k| !bundle_cached(k))
            .cloned()
            .collect()
    };

    for key in &todo {
        let target = cache_dir().join(key);
        if bundle_cached(key) {
            println!("# {key}: already cached ({})", target.display());
            continue;
        }
        let file = format!("{key}.tar.gz");
        println!("# {key}");
        println!("curl -fL -o {file} '{BUNDLE_BASE}/{file}'");
        match KNOWN_SHA256.iter().find(|(k, _)| k == key) {
            Some((_, sha)) => println!("echo '{sha}  {file}' | sha256sum -c -"),
            None => println!("# (no recorded sha256 for {key}: check it before extracting)"),
        }
        println!("mkdir -p '{}'", target.display());
        println!("tar -xzf {file} -C '{}'", target.display());
    }
    if todo.is_empty() {
        println!("nothing to do — all needed bundles are cached");
    }
    if !no_bundle.is_empty() && !explicit {
        println!();
        println!("  note: no language bundle for: {}", no_bundle.join(", "));
        println!("  those models must ship their own phonetic front-end (doctor checks)");
    }
    ExitCode::SUCCESS
}
