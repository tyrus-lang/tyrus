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
mod binary128;
mod binary_heap;
mod binomial_heap;
mod bitset;
mod bloom_filter;
mod bubble_sort;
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
mod decimal;
mod deque;
mod double_linked_list;
mod env;
mod executor;
mod fenwick_tree;
mod figlet;
mod flow;
mod fs;
mod graph;
mod hld;
mod http;
mod json;
mod lca;
mod linked_list;
mod map;
mod math;
mod mst;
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
mod search;
mod segment_tree;
mod segment_tree_lazy;
mod set;
mod skip_list;
mod sorted_avl;
mod sorted_map;
mod sorted_set;
mod sorting;
mod sparse_table;
mod splay_tree;
mod string_search;
mod strings;
mod structure;
mod style;
mod suffix_array;
mod suffix_tree;
mod temporal;
mod treap;
mod trie;
mod types;
mod union_find;
mod validation;

pub use arrays::*;
pub use avl_tree::*;
pub use binary_heap::*;
pub use binomial_heap::*;
pub use bitset::*;
pub use bloom_filter::*;
pub use bubble_sort::*;
pub use centroid::*;
pub use cli::*;
pub use cors::*;
pub use counter::*;
pub use crypto::*;
pub use decimal::*;
pub use deque::*;
pub use double_linked_list::*;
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
