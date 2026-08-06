//! Native splay tree runtime for `tyrus:algorithm`.
//!
//! Every `insert`/`contains` splays the accessed node (or the last node on the
//! search path for a miss) to the root, bringing recently accessed elements to
//! the top. Splaying is the standard recursive formulation: zig for a direct
//! child, zig-zig for two consecutive moves in the same direction, zig-zag for
//! opposite directions.
//!
//! # FFI safety contract
//!
//! All pointers must be non-null and point to valid `TyrusSplayTree`
//! allocations. `insert`/`contains` receive a pointer to `element_size` bytes
//! describing one element; the bytes are copied into the tree, so the caller
//! retains ownership of its buffer. Duplicate keys are ignored: inserting an
//! existing key splays the existing node and leaves the tree unchanged.

/// Opaque splay tree handle shared with generated code through a raw pointer.
pub struct TyrusSplayTree {
    root: Option<Box<SplayNode>>,
    len: usize,
    element_size: usize,
    compare: Option<unsafe extern "C" fn(*const u8, *const u8) -> i32>,
}

struct SplayNode {
    key: Box<[u8]>,
    left: Option<Box<SplayNode>>,
    right: Option<Box<SplayNode>>,
}

unsafe impl Send for TyrusSplayTree {}
unsafe impl Sync for TyrusSplayTree {}

fn rotate_right(mut node: Box<SplayNode>) -> Box<SplayNode> {
    let mut pivot = node.left.take().expect("rotate_right requires a left child");
    node.left = pivot.right.take();
    pivot.right = Some(node);
    pivot
}

fn rotate_left(mut node: Box<SplayNode>) -> Box<SplayNode> {
    let mut pivot = node.right.take().expect("rotate_left requires a right child");
    node.right = pivot.left.take();
    pivot.left = Some(node);
    pivot
}

/// Splays the node holding `key` (or the last node on its search path) to the
/// root and returns the new root.
fn splay(
    mut root: Box<SplayNode>,
    key: &[u8],
    compare: &dyn Fn(&[u8], &[u8]) -> i32,
) -> Box<SplayNode> {
    let cmp = compare(key, &root.key);
    if cmp == 0 {
        return root;
    }
    if cmp < 0 {
        let Some(mut left) = root.left.take() else {
            return root;
        };
        let lcmp = compare(key, &left.key);
        if lcmp < 0 {
            // zig-zig (left-left): splay within left.left, then two right rotations.
            let ll = left.left.take();
            let new_ll = match ll {
                Some(ll) => Some(splay(ll, key, compare)),
                None => None,
            };
            left.left = new_ll;
            root.left = Some(left);
            let first = rotate_right(root);
            if first.left.is_some() {
                rotate_right(first)
            } else {
                first
            }
        } else if lcmp > 0 {
            // zig-zag (left-right): splay within left.right, rotate left child
            // left, then root right.
            let lr = left.right.take();
            let new_lr = match lr {
                Some(lr) => Some(splay(lr, key, compare)),
                None => None,
            };
            left.right = new_lr;
            if left.right.is_some() {
                left = rotate_left(left);
            }
            root.left = Some(left);
            rotate_right(root)
        } else {
            // zig: key is the left child — rotate right once.
            root.left = left.right.take();
            left.right = Some(root);
            left
        }
    } else {
        let Some(mut right) = root.right.take() else {
            return root;
        };
        let rcmp = compare(key, &right.key);
        if rcmp > 0 {
            // zig-zig (right-right).
            let rr = right.right.take();
            let new_rr = match rr {
                Some(rr) => Some(splay(rr, key, compare)),
                None => None,
            };
            right.right = new_rr;
            root.right = Some(right);
            let first = rotate_left(root);
            if first.right.is_some() {
                rotate_left(first)
            } else {
                first
            }
        } else if rcmp < 0 {
            // zig-zag (right-left).
            let rl = right.left.take();
            let new_rl = match rl {
                Some(rl) => Some(splay(rl, key, compare)),
                None => None,
            };
            right.left = new_rl;
            if right.left.is_some() {
                right = rotate_right(right);
            }
            root.right = Some(right);
            rotate_left(root)
        } else {
            // zig: key is the right child — rotate left once.
            root.right = right.left.take();
            right.left = Some(root);
            right
        }
    }
}

/// Creates a new empty splay tree.
///
/// `element_size` is the size in bytes of each element.
/// `compare` is an optional comparison function: returns > 0 if a > b, < 0 if a < b, 0 if equal.
#[no_mangle]
pub unsafe extern "C" fn tyrus_splay_tree_new(
    element_size: usize,
    compare: Option<unsafe extern "C" fn(*const u8, *const u8) -> i32>,
) -> *mut TyrusSplayTree {
    let tree = Box::new(TyrusSplayTree {
        root: None,
        len: 0,
        element_size,
        compare,
    });
    Box::into_raw(tree)
}

/// Inserts a copy of the element, splaying it to the root. Duplicates are ignored.
#[no_mangle]
pub unsafe extern "C" fn tyrus_splay_tree_insert(
    tree: *mut TyrusSplayTree,
    element: *const u8,
) {
    let tree = &mut *tree;
    let compare_fn = tree.compare;
    let compare: &dyn Fn(&[u8], &[u8]) -> i32 =
        &move |a: &[u8], b: &[u8]| match compare_fn {
            Some(f) => f(a.as_ptr(), b.as_ptr()),
            None => 0,
        };
    let key = std::slice::from_raw_parts(element, tree.element_size);
    let splayed = match tree.root.take() {
        Some(root) => splay(root, key, compare),
        None => {
            tree.root = Some(Box::new(SplayNode {
                key: key.to_vec().into_boxed_slice(),
                left: None,
                right: None,
            }));
            tree.len += 1;
            return;
        }
    };
    if compare(key, &splayed.key) == 0 {
        tree.root = Some(splayed);
        return;
    }
    let key_slice = key.to_vec().into_boxed_slice();
    let mut new_node = Box::new(SplayNode {
        key: key_slice,
        left: None,
        right: None,
    });
    if compare(key, &splayed.key) < 0 {
        // Splayed root is the successor: new node becomes root, keeping the
        // old root's left subtree on its left.
        let mut splayed = splayed;
        new_node.left = splayed.left.take();
        new_node.right = Some(splayed);
    } else {
        // Splayed root is the predecessor: new node becomes root, keeping the
        // old root's right subtree on its right.
        let mut splayed = splayed;
        new_node.right = splayed.right.take();
        new_node.left = Some(splayed);
    }
    tree.root = Some(new_node);
    tree.len += 1;
}

/// Returns true if the tree contains the given element, splaying it to the root.
#[no_mangle]
pub unsafe extern "C" fn tyrus_splay_tree_contains(
    tree: *mut TyrusSplayTree,
    element: *const u8,
) -> bool {
    let tree = &mut *tree;
    let compare_fn = tree.compare;
    let compare: &dyn Fn(&[u8], &[u8]) -> i32 =
        &move |a: &[u8], b: &[u8]| match compare_fn {
            Some(f) => f(a.as_ptr(), b.as_ptr()),
            None => 0,
        };
    let key = std::slice::from_raw_parts(element, tree.element_size);
    let Some(splayed) = tree.root.take().map(|root| splay(root, key, compare)) else {
        return false;
    };
    let found = compare(key, &splayed.key) == 0;
    tree.root = Some(splayed);
    found
}

/// Returns the number of distinct elements in the tree.
#[no_mangle]
pub unsafe extern "C" fn tyrus_splay_tree_len(tree: *const TyrusSplayTree) -> usize {
    (*tree).len
}

/// Returns true if the tree is empty.
#[no_mangle]
pub unsafe extern "C" fn tyrus_splay_tree_is_empty(tree: *const TyrusSplayTree) -> bool {
    (*tree).len == 0
}

/// Frees the tree and all of its nodes.
#[no_mangle]
pub unsafe extern "C" fn tyrus_splay_tree_free(tree: *mut TyrusSplayTree) {
    if !tree.is_null() {
        drop(Box::from_raw(tree));
    }
}
