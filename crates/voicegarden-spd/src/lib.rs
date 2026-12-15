//! VoiceGarden-SPD internals shared between the `sd_voicegarden-spd` module
//! binary and the `voicegarden-spd` management CLI.
//!
//! Local-only build: no cloud engines, no network code paths in this
//! crate, and every process starts by sandboxing itself (see [`sandbox`]).

// The module_* callbacks are extern "C" entry points invoked by
// libspeechd_module with pointers it owns; their signatures are fixed by
// the C header, so the raw-pointer lints don't apply.
#![allow(
    clippy::not_unsafe_ptr_arg_deref,
    clippy::missing_safety_doc,
    non_camel_case_types
)]

pub mod callbacks;
pub mod clones;
pub mod config;
pub mod glue;
pub mod icons;
pub mod installer;
pub mod pipeline;
pub mod preprocess;
pub mod preview;
pub mod sandbox;
pub mod ssml;
pub mod voices;
