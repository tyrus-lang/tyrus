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

#[global_allocator]
static ALLOC: dlmalloc::GlobalDlmalloc = dlmalloc::GlobalDlmalloc;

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
