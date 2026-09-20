//! Native runtime services exposed to generated tyrus programs through a C ABI.
//!
//! # Safety
//!
//! This crate is an internal ABI boundary, not a general-purpose Rust API. Generated code must pass non-null, correctly aligned pointers to live values of the declared ABI type; buffers must remain valid for the complete call, their lengths and capacities must describe the same allocation, and ownership may be transferred only by functions whose contract explicitly consumes or returns it. Calling these exports manually without preserving those invariants can cause undefined behavior.

#![allow(
    clippy::missing_safety_doc,
    reason = "the exported functions form an internal compiler/runtime C ABI whose pointer invariants are enforced by generated code"
)]

use axum::body::{to_bytes, Body, Bytes};
use axum::extract::Request;
use axum::http::{HeaderName, HeaderValue, Method, Response, StatusCode};
use axum::routing::{connect, delete, get, head, options, patch, post, put, trace, MethodRouter};
use axum::Router;
use std::ffi::c_void;
use std::ffi::CString;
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
// interposed symbol, every release then reports `Invalid free()` against an address memcheck
// believes was never allocated. A leak corpus run that way is not merely noisy, it is blind: real
// leaks cannot be distinguished from that noise. Linking the crate without registering it here is
// enough to restore a clean memcheck run (verified: 0 errors), so the feature only gates this
// declaration and leaves the dependency in place.
#[cfg(not(feature = "system-allocator"))]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod abi;
mod arrays;
mod async_payload;
mod avl_tree;
mod binary128;
mod binary_heap;
mod binomial_heap;
mod bitset;
mod bloom_filter;
mod centroid;
mod channel;
mod cli;
mod closure;
mod cors;
mod counter;
mod crypto;
#[cfg(feature = "benchmarking")]
pub mod crypto_bench;
#[cfg(feature = "fuzzing")]
pub mod crypto_fuzz;
mod decimal;
mod deque;
mod double_linked_list;
mod encoding;
mod env;
mod executor;
mod fenwick_tree;
mod fetch_policy;
mod figlet;
mod flow;
mod fs;
mod graph;
mod hld;
mod http;
mod http_client;
mod http_dev_tls;
mod http_docs;
mod http_multipart;
mod http_tls;
mod http_websocket;
mod json;
mod lca;
mod linked_list;
mod map;
mod math;
mod memory;
mod mst;
mod mutex;
mod net;
mod net_probe;
mod net_resolve;
mod net_tcp;
mod net_udp;
mod os;
mod panic;
mod path;
mod paths;
mod print_lock;
mod process;
mod promise;
mod promise_capability;
mod promise_chains;
mod promise_combinators;
mod red_black_tree;
mod rwlock;
mod search;
mod segment_tree;
mod segment_tree_lazy;
mod semaphore;
mod set;
mod skip_list;
mod sorted_avl;
mod sorted_map;
mod sorted_set;
mod sorting;
mod sparse_table;
mod splay_tree;
mod stream;
mod string_search;
mod strings;
mod strings_core;
mod structure;
mod style;
mod suffix_array;
mod suffix_tree;
mod task_combinators;
mod temporal;
mod test;
mod treap;
mod trie;
mod types;
mod union_find;
mod validation;

pub use abi::*;
pub use arrays::*;
pub use avl_tree::*;
pub use binary_heap::*;
pub use binomial_heap::*;
pub use bitset::*;
pub use bloom_filter::*;
pub use centroid::*;
pub use channel::*;
pub use cli::*;
pub use cors::*;
pub use counter::*;
pub use crypto::*;
pub use decimal::*;
pub use deque::*;
pub use double_linked_list::*;
pub use encoding::*;
pub use env::*;
pub use executor::*;
pub use fenwick_tree::*;
pub use figlet::*;
pub use flow::*;
pub use fs::*;
pub use graph::*;
pub use hld::*;
pub use http::*;
pub use json::*;
pub use lca::*;
pub use linked_list::*;
pub use map::*;
pub use memory::*;
pub use mst::*;
pub use net::*;
pub use net_probe::*;
pub use net_resolve::*;
pub use net_tcp::*;
pub use net_udp::*;
pub use os::*;
pub use panic::*;
pub use path::*;
pub use promise::*;
pub use red_black_tree::*;
pub use search::*;
pub use segment_tree::*;
pub use segment_tree_lazy::*;
pub use set::*;
pub use skip_list::*;
pub use sorted_map::*;
pub use sorted_set::*;
pub use sorting::*;
pub use sparse_table::*;
pub use splay_tree::*;
pub use string_search::*;
pub use strings::*;
pub use structure::*;
pub use style::*;
pub use suffix_array::*;
pub use suffix_tree::*;
pub use test::*;
pub use treap::*;
pub use trie::*;
pub use types::*;
pub use union_find::*;
pub use validation::*;

use types::text;

// Default HTTP request body limit, matching Axum's `DefaultBodyLimit` (2 MB).
const MAX_REQUEST_BODY: usize = 2 * 1024 * 1024;

#[cfg(test)]
#[path = "../tests/unit/http_runtime.rs"]
mod tests;
