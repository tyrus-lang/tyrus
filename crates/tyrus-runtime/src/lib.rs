//! Native runtime services exposed to generated tyrus programs through a C ABI.
//!
//! # Safety
//!
//! This crate is an internal ABI boundary, not a general-purpose Rust API. Generated code must pass non-null, correctly aligned pointers to live values of the declared ABI type; buffers must remain valid for the complete call, their lengths and capacities must describe the same allocation, and ownership may be transferred only by functions whose contract explicitly consumes or returns it. Calling these exports manually without preserving those invariants can cause undefined behavior.

#![allow(
    clippy::missing_safety_doc,
    reason = "the exported functions form an internal compiler/runtime C ABI whose pointer invariants are enforced by generated code"
)]

use axum::body::{to_bytes, Body};
use axum::extract::Request;
use axum::http::{HeaderName, HeaderValue, Method, Response, StatusCode};
use axum::routing::{any, connect, delete, get, head, options, patch, post, put, trace};
use axum::Router;
use std::ffi::c_void;
use std::ffi::{c_char, CStr, CString};
use std::net::SocketAddr;
use std::ptr;
use std::time::Duration;
use tower_http::cors::{AllowHeaders, AllowMethods, AllowOrigin, Any, CorsLayer, ExposeHeaders};

// This crate is linked as a staticlib into both the `tyrus` compiler binary and every binary
// generated for a user program, so declaring the global allocator once here covers both. The
// `override` feature is required: without it, mimalloc only replaces Rust's `GlobalAlloc` (this
// crate's own `Vec`/`String`/`HashMap` usage), not the raw libc `malloc`/`free`/`calloc`/`realloc`
// symbols that the LLVM IR generated for a tyrus program's `string`/array types calls directly
// (see `declare_libc_fn` in `crates/tyrus-codegen`, which never goes through Rust's allocator API).
//
// The `system-allocator` feature opts back out, and `scripts/leak-check*` build with it for a
// reason: valgrind's memcheck cannot see through mimalloc. mimalloc serves allocations from its own
// mmap'd arena, which memcheck never records, while the `free` calls still land on memcheck's
// interposed symbol — every release then reports `Invalid free()` against an address memcheck
// believes was never allocated. A leak corpus run that way is not merely noisy, it is blind: real
// leaks cannot be distinguished from that noise. Linking the crate without registering it here is
// enough to restore a clean memcheck run (verified: 0 errors), so the feature only gates this
// declaration and leaves the dependency in place.
#[cfg(not(feature = "system-allocator"))]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod arrays;
mod async_payload;
mod binary128;
mod cli;
mod closure;
mod cors;
mod crypto;
#[cfg(feature = "benchmarking")]
pub mod crypto_bench;
#[cfg(feature = "fuzzing")]
pub mod crypto_fuzz;
mod decimal;
mod env;
mod executor;
mod figlet;
mod fs;
mod http;
mod json;
mod map;
mod math;
mod os;
mod panic;
mod path;
mod print_lock;
mod process;
mod promise;
mod promise_capability;
mod promise_chains;
mod promise_combinators;
mod set;
mod strings;
mod strings_core;
mod style;
mod temporal;
mod types;
mod validation;

pub use arrays::*;
pub use cli::*;
pub use cors::*;
pub use crypto::*;
pub use decimal::*;
pub use env::*;
pub use executor::*;
pub use figlet::*;
pub use fs::*;
pub use http::*;
pub use json::*;
pub use map::*;
pub use os::*;
pub use panic::*;
pub use path::*;
pub use promise::*;
pub use set::*;
pub use strings::*;
pub use style::*;
pub use types::*;
pub use validation::*;

use types::text;

// Default HTTP request body limit, matching Axum's `DefaultBodyLimit` (2 MB).
const MAX_REQUEST_BODY: usize = 2 * 1024 * 1024;

#[cfg(test)]
#[path = "../tests/unit/http_runtime.rs"]
mod tests;
