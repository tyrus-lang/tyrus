//! WASM-compatible runtime services for Tyrus programs.
//!
//! This crate provides the same C ABI as `tyrus-runtime` but compiled for
//! `wasm32-unknown-unknown`. It implements essential functions (strings,
//! arrays, maps, math, formatting, parsing) and stubs out OS/network/filesystem
//! functions that cannot run in a browser sandbox.

#![allow(
    clippy::missing_safety_doc,
    reason = "exported functions form an internal compiler/runtime C ABI"
)]

// wasm32 only: dlmalloc backs this allocator and is meant for the WASM/no-std
// target, so installing it as the global allocator on the host segfaults the
// process before `main` — which silently made every `cargo test` in this crate
// unrunnable (not even `--list` worked). On the host the system allocator is
// used instead, so the tests exercise the same code with a working heap.
// The shared modules below are written against the native crate root, where
// `use super::*` resolves these. Mirroring the imports here is what lets the
// same source compile in both crates.
use std::ffi::{c_char, c_void, CStr, CString};
use std::ptr;

#[cfg(target_arch = "wasm32")]
#[global_allocator]
static ALLOC: alloc::OomReporting = alloc::OomReporting;

pub mod alloc;
#[path = "../../tyrus-runtime/src/arrays.rs"]
pub mod arrays;
pub mod chars;
pub mod closure;
pub mod decimal;
pub use decimal::TyrusDecimal;
pub mod format;
pub mod maps;
// Shared verbatim with the native runtime instead of reimplemented here.
// Keeping a second copy is what let the two drift: the hand-written wasm
// version had 51 of the 61 functions and disagreed on the signatures of
// `factorial`, `fibonacci` and `mean`, so those either traded a silent trap
// stub for a call or were missing outright. This module is pure computation
// over `TyrusArray`, so the only target-specific piece is `random_range`,
// which is `#[cfg]`-split inside the shared file.
#[path = "../../tyrus-runtime/src/math.rs"]
pub mod math;
pub mod output;
pub mod panic;
pub use panic::tyrus_panic;
pub mod parse;
pub mod strings;
pub mod stubs;
pub mod types;
pub use types::*;
pub mod validation;
