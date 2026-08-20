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
#[cfg(target_arch = "wasm32")]
#[global_allocator]
static ALLOC: alloc::OomReporting = alloc::OomReporting;

pub mod alloc;
pub mod arrays;
pub mod chars;
pub mod closure;
pub mod decimal;
pub mod format;
pub mod maps;
pub mod math;
pub mod output;
pub mod panic;
pub mod parse;
pub mod strings;
pub mod stubs;
pub mod types;
pub mod validation;
