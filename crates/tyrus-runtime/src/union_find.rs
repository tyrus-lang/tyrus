//! Native Union-Find (Disjoint Set Union) runtime for `tyrus:algorithm`.
//!
//! # FFI safety contract
//!
//! All pointers must be non-null and point to valid `TyrusUnionFind` allocations.
//! Element indices must be within `[0, size)`.

/// Internal Union-Find node with path compression and union by rank.
struct UfNode {
    parent: usize,
    rank: u32,
}

/// Opaque Union-Find handle shared with generated code through a raw pointer.
pub struct TyrusUnionFind {
    nodes: Vec<UfNode>,
    set_count: usize,
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_union_find_new(size: usize) -> *mut TyrusUnionFind {
    let nodes: Vec<UfNode> = (0..size).map(|i| UfNode { parent: i, rank: 0 }).collect();
    let uf = Box::new(TyrusUnionFind {
        nodes,
        set_count: size,
    });
    Box::into_raw(uf)
}

unsafe fn find_root(uf: &mut TyrusUnionFind, mut x: usize) -> usize {
    let mut root = x;
    while uf.nodes[root].parent != root {
        root = uf.nodes[root].parent;
    }
    // Path compression
    while uf.nodes[x].parent != x {
        let next = uf.nodes[x].parent;
        uf.nodes[x].parent = root;
        x = next;
    }
    root
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_union_find_find(uf: *mut TyrusUnionFind, x: usize) -> usize {
    let uf = &mut *uf;
    find_root(uf, x)
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_union_find_union(
    uf: *mut TyrusUnionFind,
    x: usize,
    y: usize,
) -> bool {
    let uf = &mut *uf;
    let rx = find_root(uf, x);
    let ry = find_root(uf, y);
    if rx == ry {
        return false;
    }
    // Union by rank
    match uf.nodes[rx].rank.cmp(&uf.nodes[ry].rank) {
        std::cmp::Ordering::Less => uf.nodes[rx].parent = ry,
        std::cmp::Ordering::Greater => uf.nodes[ry].parent = rx,
        std::cmp::Ordering::Equal => {
            uf.nodes[ry].parent = rx;
            uf.nodes[rx].rank += 1;
        }
    }
    uf.set_count -= 1;
    true
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_union_find_connected(
    uf: *mut TyrusUnionFind,
    x: usize,
    y: usize,
) -> bool {
    let uf = &mut *uf;
    find_root(uf, x) == find_root(uf, y)
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_union_find_set_count(uf: *const TyrusUnionFind) -> usize {
    (*uf).set_count
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_union_find_free(uf: *mut TyrusUnionFind) {
    if !uf.is_null() {
        drop(Box::from_raw(uf));
    }
}
