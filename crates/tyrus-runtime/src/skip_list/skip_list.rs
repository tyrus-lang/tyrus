//! Native skip list runtime for `tyrus:algorithm`.
//!
//! # FFI safety contract
//!
//! All pointers must be non-null and point to valid `TyrusSkipList`
//! allocations. `insert`/`remove`/`contains` receive a pointer to
//! `element_size` bytes describing one element; the bytes are copied into the
//! list, so the caller retains ownership of its buffer. `min`/`max` return a
//! freshly `malloc`ed copy of the extreme element (matching the compiler's
//! nullable-pointer `T?` representation) or null when the list is empty; the
//! caller owns that allocation.

use super::*;
use std::ptr;
use std::sync::atomic::{AtomicU64, Ordering};

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
}

/// Maximum number of forward levels a node may occupy (top level included).
const MAX_LEVEL: usize = 16;

/// Sentinel index meaning "no node at this level".
const NONE: usize = usize::MAX;

/// Seed counter so every list starts with a different, nonzero xorshift state
/// while staying deterministic within a run.
static SEED: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);

/// A node in the skip list. Keys are stored as byte copies and ordered with
/// the generated `compare` function, exactly like the balanced trees.
struct SkipNode {
    key: Vec<u8>,
    next: Vec<usize>,
}

/// Opaque skip list handle shared with generated code through a raw pointer.
///
/// Nodes live in the `nodes` arena addressed by position; level 0 forms the
/// fully ordered chain and higher levels are the skip pointers. Removed nodes
/// are recycled through `free`, so memory stays bounded by the peak size even
/// under repeated insert/remove cycles.
pub struct TyrusSkipList {
    // Not `Vec<Box<SkipNode>>`: every reference to a node goes through its
    // index into this arena, and no address is held across a push, so the
    // indirection bought nothing but an allocation per node.
    nodes: Vec<SkipNode>,
    free: Vec<usize>,
    head: usize,
    level: usize,
    len: usize,
    element_size: usize,
    compare: Option<unsafe extern "C" fn(*const u8, *const u8) -> i32>,
    rng: u64,
}

impl TyrusSkipList {
    fn compare_bytes(&self, a: &[u8], b: &[u8]) -> i32 {
        match self.compare {
            Some(f) => unsafe { f(a.as_ptr(), b.as_ptr()) },
            None => 0,
        }
    }

    fn node_less(&self, idx: usize, key: &[u8]) -> bool {
        self.compare_bytes(&self.nodes[idx].key, key) < 0
    }

    fn random_level(&mut self) -> usize {
        let mut lvl = 0;
        while lvl < MAX_LEVEL {
            self.rng ^= self.rng << 13;
            self.rng ^= self.rng >> 7;
            self.rng ^= self.rng << 17;
            if self.rng & 1 == 0 {
                break;
            }
            lvl += 1;
        }
        lvl
    }

    fn allocate_node(&mut self, key: &[u8], new_level: usize) -> usize {
        match self.free.pop() {
            Some(recycled) => {
                self.nodes[recycled] = SkipNode {
                    key: key.to_vec(),
                    next: vec![NONE; new_level + 1],
                };
                recycled
            }
            None => {
                self.nodes.push(SkipNode {
                    key: key.to_vec(),
                    next: vec![NONE; new_level + 1],
                });
                self.nodes.len() - 1
            }
        }
    }
}

/// Creates a new empty skip list.
///
/// `element_size` is the size in bytes of each element. `compare` is an
/// optional comparison function: returns > 0 if a > b, < 0 if a < b, 0 if equal.
#[no_mangle]
pub unsafe extern "C" fn tyrus_skip_list_new(
    element_size: usize,
    compare: Option<unsafe extern "C" fn(*const u8, *const u8) -> i32>,
) -> *mut TyrusSkipList {
    let sentinel = SkipNode {
        key: Vec::new(),
        next: vec![NONE; MAX_LEVEL + 1],
    };
    let seed = SEED.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed);
    let list = Box::new(TyrusSkipList {
        nodes: vec![sentinel],
        free: Vec::new(),
        head: 0,
        level: 0,
        len: 0,
        element_size,
        compare,
        rng: if seed == 0 {
            0x853C_49E6_748F_EA9B
        } else {
            seed
        },
    });
    Box::into_raw(list)
}

/// Inserts a copy of the element, returning true when it was newly added and
/// false when the list already contained an equal element.
#[no_mangle]
// `i` is a skip-list level, not a position in one collection: the same index
// selects a slot in `update`, a link in `nodes[..].next`, and the level being
// rewritten. Iterating `update` would hand out one of the three and hide the
// other two.
#[allow(clippy::needless_range_loop)]
pub unsafe extern "C" fn tyrus_skip_list_insert(
    list: *mut TyrusSkipList,
    element: *const u8,
) -> bool {
    let list = &mut *list;
    let key = std::slice::from_raw_parts(element, list.element_size);
    let mut update = [list.head; MAX_LEVEL + 1];
    let mut current = list.head;
    for i in (0..=list.level).rev() {
        loop {
            let next = list.nodes[current].next[i];
            if next == NONE || !list.node_less(next, key) {
                break;
            }
            current = next;
        }
        update[i] = current;
    }
    let first = list.nodes[current].next[0];
    if first != NONE && list.compare_bytes(&list.nodes[first].key, key) == 0 {
        return false;
    }
    let new_level = list.random_level();
    if new_level > list.level {
        for i in list.level + 1..=new_level {
            update[i] = list.head;
        }
        list.level = new_level;
    }
    let idx = list.allocate_node(key, new_level);
    for i in 0..=new_level {
        let upd = update[i];
        let link = list.nodes[upd].next[i];
        list.nodes[idx].next[i] = link;
        list.nodes[upd].next[i] = idx;
    }
    list.len += 1;
    true
}

/// Removes the given element, returning true when it was present.
#[no_mangle]
// `i` is a skip-list level, not a position in one collection: the same index
// selects a slot in `update`, a link in `nodes[..].next`, and the level being
// rewritten. Iterating `update` would hand out one of the three and hide the
// other two.
#[allow(clippy::needless_range_loop)]
pub unsafe extern "C" fn tyrus_skip_list_remove(
    list: *mut TyrusSkipList,
    element: *const u8,
) -> bool {
    let list = &mut *list;
    let key = std::slice::from_raw_parts(element, list.element_size);
    let mut update = [list.head; MAX_LEVEL + 1];
    let mut current = list.head;
    for i in (0..=list.level).rev() {
        loop {
            let next = list.nodes[current].next[i];
            if next == NONE || !list.node_less(next, key) {
                break;
            }
            current = next;
        }
        update[i] = current;
    }
    let target = list.nodes[current].next[0];
    if target == NONE || list.compare_bytes(&list.nodes[target].key, key) != 0 {
        return false;
    }
    for i in 0..=list.level {
        if list.nodes[update[i]].next[i] == target {
            let link = list.nodes[target].next[i];
            list.nodes[update[i]].next[i] = link;
        }
    }
    while list.level > 0 && list.nodes[list.head].next[list.level] == NONE {
        list.level -= 1;
    }
    list.free.push(target);
    list.len -= 1;
    true
}

/// Returns true if the list contains the given element.
#[no_mangle]
pub unsafe extern "C" fn tyrus_skip_list_contains(
    list: *const TyrusSkipList,
    element: *const u8,
) -> bool {
    let list = &*list;
    let key = std::slice::from_raw_parts(element, list.element_size);
    let mut current = list.head;
    for i in (0..=list.level).rev() {
        loop {
            let next = list.nodes[current].next[i];
            if next == NONE || !list.node_less(next, key) {
                break;
            }
            current = next;
        }
    }
    let first = list.nodes[current].next[0];
    first != NONE && list.compare_bytes(&list.nodes[first].key, key) == 0
}

fn extreme(list: &TyrusSkipList, want_max: bool) -> *mut u8 {
    if list.len == 0 {
        return ptr::null_mut();
    }
    let mut current = list.nodes[list.head].next[0];
    if want_max {
        loop {
            let next = list.nodes[current].next[0];
            if next == NONE {
                break;
            }
            current = next;
        }
    }
    let storage = unsafe { malloc(list.element_size.max(1)).cast::<u8>() };
    if storage.is_null() {
        return ptr::null_mut();
    }
    unsafe {
        std::ptr::copy_nonoverlapping(list.nodes[current].key.as_ptr(), storage, list.element_size);
    }
    storage
}

/// Returns a freshly allocated copy of the smallest element, or null when the
/// list is empty.
#[no_mangle]
pub unsafe extern "C" fn tyrus_skip_list_min(list: *const TyrusSkipList) -> *mut u8 {
    extreme(&*list, false)
}

/// Returns a freshly allocated copy of the largest element, or null when the
/// list is empty.
#[no_mangle]
pub unsafe extern "C" fn tyrus_skip_list_max(list: *const TyrusSkipList) -> *mut u8 {
    extreme(&*list, true)
}

/// Returns the number of distinct elements in the list.
#[no_mangle]
pub unsafe extern "C" fn tyrus_skip_list_len(list: *const TyrusSkipList) -> usize {
    (*list).len
}

/// Returns true if the list is empty.
#[no_mangle]
pub unsafe extern "C" fn tyrus_skip_list_is_empty(list: *const TyrusSkipList) -> bool {
    (*list).len == 0
}

/// Removes every element from the list.
#[no_mangle]
pub unsafe extern "C" fn tyrus_skip_list_clear(list: *mut TyrusSkipList) {
    let list = &mut *list;
    list.nodes.clear();
    list.free.clear();
    list.nodes.push(SkipNode {
        key: Vec::new(),
        next: vec![NONE; MAX_LEVEL + 1],
    });
    list.level = 0;
    list.len = 0;
}

/// Frees the list and all of its nodes.
#[no_mangle]
pub unsafe extern "C" fn tyrus_skip_list_free(list: *mut TyrusSkipList) {
    if !list.is_null() {
        drop(Box::from_raw(list));
    }
}
