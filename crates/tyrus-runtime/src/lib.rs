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

mod abi;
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
mod net;
mod net_probe;
mod net_resolve;
mod net_tcp;
mod net_udp;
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
mod style;
mod temporal;
mod types;
mod validation;

pub use abi::*;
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
pub use net::*;
pub use net_probe::*;
pub use net_resolve::*;
pub use net_tcp::*;
pub use net_udp::*;
pub use os::*;
pub use panic::*;
pub use path::*;
pub use promise::*;
pub use set::*;
pub use strings::*;
pub use style::*;
pub use types::*;
pub use validation::*;

use abi::text;

// Default HTTP request body limit, matching Axum's `DefaultBodyLimit` (2 MB).
const MAX_REQUEST_BODY: usize = 2 * 1024 * 1024;

#[cfg(test)]
#[path = "../tests/unit/http_runtime.rs"]
mod tests;
