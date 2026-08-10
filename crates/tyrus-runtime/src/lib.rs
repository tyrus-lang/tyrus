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

mod arrays;
mod async_payload;
mod avl_tree;
mod binary_heap;
mod binomial_heap;
mod bitset;
mod bloom_filter;
mod centroid;
mod cli;
mod closure;
mod cors;
mod counter;
mod crypto;
#[cfg(feature = "benchmarking")]
pub mod crypto_bench;
#[cfg(feature = "fuzzing")]
pub mod crypto_fuzz;
mod deque;
mod double_linked_list;
mod env;
mod executor;
mod fenwick_tree;
mod figlet;
mod graph;
mod hld;
mod http;
mod json;
mod lca;
mod linked_list;
mod map;
mod panic;
mod path;
mod process;
mod promise;
mod promise_capability;
mod promise_chains;
mod promise_combinators;
mod red_black_tree;
mod segment_tree;
mod segment_tree_lazy;
mod set;
mod skip_list;
mod sorted_avl;
mod sorted_map;
mod sorted_set;
mod sparse_table;
mod splay_tree;
mod strings;
mod style;
mod suffix_array;
mod suffix_tree;
mod treap;
mod trie;
mod types;
mod union_find;
mod validation;

pub use arrays::*;
pub use avl_tree::*;
pub use binary_heap::*;
pub use bloom_filter::*;
pub use centroid::*;
pub use cli::*;
pub use cors::*;
pub use counter::*;
pub use crypto::*;
pub use deque::*;
pub use env::*;
pub use executor::*;
pub use fenwick_tree::*;
pub use figlet::*;
pub use graph::*;
pub use http::*;
pub use json::*;
pub use map::*;
pub use panic::*;
pub use path::*;
pub use promise::*;
pub use red_black_tree::*;
pub use segment_tree::*;
pub use segment_tree_lazy::*;
pub use set::*;
pub use skip_list::*;
pub use sorted_map::*;
pub use sorted_set::*;
pub use sparse_table::*;
pub use splay_tree::*;
pub use strings::*;
pub use style::*;
pub use suffix_array::*;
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
