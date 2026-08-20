//! Native trie runtime for `tyrus:algorithm`.
//!
//! # FFI safety contract
//!
//! All pointers must be non-null and point to valid `TyrusTrie` allocations.
//! `insert`, `search`, and `startsWith` receive a pointer to a stack slot that
//! holds a NUL-terminated C string; the runtime copies the bytes on insert, so
//! the caller retains ownership of its buffer. The trie stores strings as raw
//! UTF-8 bytes.

use std::collections::HashMap;
use std::ffi::CStr;

/// Opaque trie handle shared with generated code through a raw pointer.
pub struct TyrusTrie {
    root: TrieNode,
    len: usize,
}

struct TrieNode {
    children: HashMap<u8, TrieNode>,
    is_end: bool,
}

impl TrieNode {
    fn new() -> Self {
        TrieNode {
            children: HashMap::new(),
            is_end: false,
        }
    }
}

fn insert_rec(node: &mut TrieNode, bytes: &[u8], inserted: &mut bool) {
    let mut node = node;
    for &byte in bytes {
        node = node.children.entry(byte).or_insert_with(TrieNode::new);
    }
    if !node.is_end {
        node.is_end = true;
        *inserted = true;
    }
}

fn find_node<'a>(node: &'a TrieNode, bytes: &[u8]) -> Option<&'a TrieNode> {
    let mut node = node;
    for &byte in bytes {
        node = node.children.get(&byte)?;
    }
    Some(node)
}

/// Creates a new empty trie.
#[no_mangle]
pub unsafe extern "C" fn tyrus_trie_new() -> *mut TyrusTrie {
    Box::into_raw(Box::new(TyrusTrie {
        root: TrieNode::new(),
        len: 0,
    }))
}

fn c_str_to_bytes(word: *const std::ffi::c_char) -> Vec<u8> {
    unsafe { CStr::from_ptr(word) }.to_bytes().to_vec()
}

/// Inserts a copy of the word. Duplicate insertions are ignored.
#[no_mangle]
pub unsafe extern "C" fn tyrus_trie_insert(trie: *mut TyrusTrie, word: *const std::ffi::c_char) {
    let trie = &mut *trie;
    let bytes = c_str_to_bytes(word);
    let mut inserted = false;
    insert_rec(&mut trie.root, &bytes, &mut inserted);
    if inserted {
        trie.len += 1;
    }
}

/// Returns true if the trie contains the word.
#[no_mangle]
pub unsafe extern "C" fn tyrus_trie_search(
    trie: *const TyrusTrie,
    word: *const std::ffi::c_char,
) -> bool {
    let trie = &*trie;
    let bytes = c_str_to_bytes(word);
    find_node(&trie.root, &bytes)
        .map(|node| node.is_end)
        .unwrap_or(false)
}

/// Returns true if the trie contains any word with the given prefix.
#[no_mangle]
pub unsafe extern "C" fn tyrus_trie_starts_with(
    trie: *const TyrusTrie,
    prefix: *const std::ffi::c_char,
) -> bool {
    let trie = &*trie;
    let bytes = c_str_to_bytes(prefix);
    find_node(&trie.root, &bytes).is_some()
}

/// Returns the number of distinct words in the trie.
#[no_mangle]
pub unsafe extern "C" fn tyrus_trie_len(trie: *const TyrusTrie) -> usize {
    (*trie).len
}

/// Returns true if the trie is empty.
#[no_mangle]
pub unsafe extern "C" fn tyrus_trie_is_empty(trie: *const TyrusTrie) -> bool {
    (*trie).len == 0
}

/// Removes all words from the trie.
#[no_mangle]
pub unsafe extern "C" fn tyrus_trie_clear(trie: *mut TyrusTrie) {
    let trie = &mut *trie;
    trie.root.children.clear();
    trie.root.is_end = false;
    trie.len = 0;
}

/// Frees the trie and all of its nodes.
#[no_mangle]
pub unsafe extern "C" fn tyrus_trie_free(trie: *mut TyrusTrie) {
    if !trie.is_null() {
        drop(Box::from_raw(trie));
    }
}
