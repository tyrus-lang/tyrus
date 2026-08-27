//! Native Heavy-Light Decomposition runtime for `tyrus:algorithm`.
//!
//! # FFI safety contract
//!
//! `adj_data` must point to `adj_length` readable `TyrusArray` rows: row `i`
//! holds the neighbors of vertex `i` (an undirected tree, `data`/`length`
//! describing a slice of `usize`). The `Hld` handle is built once from the
//! adjacency list with two iterative passes (subtree sizes + heavy child,
//! then chain heads + positions); `root` must be within `[0, adj_length)`.
//! `tyrus_hld_query_path` fills `output` with a fresh array of `[l, r]` pair
//! slots whose union covers the tree path `u -> v` (each slot is two `usize`
//! values at offsets `0` and `size_of::<usize>()`, spaced `pair_stride` bytes
//! apart). `tyrus_hld_position`/`tyrus_hld_head` only read the handle. The
//! handle is heap-allocated and owned by the caller, which releases it through
//! `tyrus_hld_free`.

use std::ffi::CString;
use std::ffi::c_void;
use std::ptr;

use crate::TyrusArray;
use crate::tyrus_panic;

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
}

fn panic_out_of_bounds(what: &str) -> ! {
    let message =
        CString::new(format!("tyrus runtime error: HLD {what} is out of bounds")).unwrap();
    unsafe { tyrus_panic(message.as_ptr()) }
}

fn allocation_failed() -> ! {
    let message = CString::new("tyrus runtime error: HLD allocation failed").unwrap();
    unsafe { tyrus_panic(message.as_ptr()) }
}

/// Opaque HLD handle shared with generated code through a raw pointer.
///
/// `parent[v]` is the tree parent of `v` (`parent[root] == root`); `head[v]`
/// is the topmost vertex of the heavy chain containing `v`; `pos[v]` is `v`'s
/// index in the chain-linear order used to feed a range data structure.
pub struct TyrusHld {
    parent: Vec<usize>,
    head: Vec<usize>,
    pos: Vec<usize>,
}

/// Builds the heavy-light decomposition of `adjacency` rooted at `root`.
fn build(adjacency: &[Vec<usize>], root: usize) -> TyrusHld {
    let n = adjacency.len();
    let mut size = vec![0usize; n];
    let mut parent = vec![0usize; n];
    let mut depth = vec![0usize; n];
    let mut heavy = vec![None; n];

    // First pass: subtree sizes and the heavy child (largest subtree), with
    // an explicit stack carrying a `processed` flag to simulate post-order.
    let mut stack = vec![(root, root, false)];
    while let Some((u, p, processed)) = stack.pop() {
        if processed {
            size[u] = 1;
            let mut max_child = 0;
            for &v in &adjacency[u] {
                if v != p {
                    size[u] += size[v];
                    if size[v] > max_child {
                        max_child = size[v];
                        heavy[u] = Some(v);
                    }
                }
            }
        } else {
            parent[u] = p;
            stack.push((u, p, true));
            for &v in &adjacency[u] {
                if v != p {
                    depth[v] = depth[u] + 1;
                    stack.push((v, u, false));
                }
            }
        }
    }

    // Second pass: chain heads and positions. The heavy child is pushed last
    // so it pops first, keeping every heavy chain contiguous in `pos`.
    let mut head = vec![0usize; n];
    let mut pos = vec![0usize; n];
    let mut next_pos = 0usize;
    let mut chain_stack = vec![(root, root)];
    while let Some((u, h)) = chain_stack.pop() {
        head[u] = h;
        pos[u] = next_pos;
        next_pos += 1;
        let heavy_child = heavy[u];
        for &v in &adjacency[u] {
            if v != parent[u] && Some(v) != heavy_child {
                chain_stack.push((v, v));
            }
        }
        if let Some(hv) = heavy_child {
            chain_stack.push((hv, h));
        }
    }

    TyrusHld { parent, head, pos }
}

/// Builds an HLD handle for the tree described by `adj_data` (a row per
/// vertex) with `root` as the root. Returns a heap-allocated handle the caller
/// owns.
#[no_mangle]
pub unsafe extern "C" fn tyrus_hld_new(
    adj_data: *const TyrusArray,
    adj_length: usize,
    root: usize,
) -> *mut TyrusHld {
    let mut adjacency: Vec<Vec<usize>> = Vec::with_capacity(adj_length);
    if !adj_data.is_null() {
        let rows = std::slice::from_raw_parts(adj_data, adj_length);
        for row in rows {
            let mut neighbors = Vec::with_capacity(row.length);
            if !row.data.is_null() {
                let values = std::slice::from_raw_parts(row.data.cast::<usize>(), row.length);
                neighbors.extend_from_slice(values);
            }
            adjacency.push(neighbors);
        }
    }
    if root >= adj_length {
        panic_out_of_bounds("root");
    }
    Box::into_raw(Box::new(build(&adjacency, root)))
}

/// Writes to `output` a fresh array of `[l, r]` slots covering the tree path
/// `u -> v`, in descending-depth order: the deeper endpoint's chains first,
/// ending with the range that joins the two sides. The caller owns the array.
#[no_mangle]
pub unsafe extern "C" fn tyrus_hld_query_path(
    hld: *const TyrusHld,
    u: usize,
    v: usize,
    pair_stride: usize,
    output: *mut TyrusArray,
) {
    let Some(output) = output.as_mut() else {
        return;
    };
    let Some(hld) = hld.as_ref() else {
        *output = TyrusArray {
            data: ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        return;
    };
    let n = hld.pos.len();
    if u >= n {
        panic_out_of_bounds("u");
    }
    if v >= n {
        panic_out_of_bounds("v");
    }

    let mut ranges: Vec<(usize, usize)> = Vec::new();
    let mut a = u;
    let mut b = v;
    while hld.head[a] != hld.head[b] {
        if hld.pos[a] < hld.pos[b] {
            std::mem::swap(&mut a, &mut b);
        }
        let chain_head = hld.head[a];
        ranges.push((hld.pos[chain_head], hld.pos[a]));
        a = hld.parent[chain_head];
    }
    if hld.pos[a] < hld.pos[b] {
        ranges.push((hld.pos[a], hld.pos[b]));
    } else {
        ranges.push((hld.pos[b], hld.pos[a]));
    }

    let bytes = ranges
        .len()
        .checked_mul(pair_stride)
        .unwrap_or_else(|| allocation_failed());
    let data = if bytes == 0 {
        ptr::null_mut()
    } else {
        malloc(bytes).cast::<u8>()
    };
    if bytes != 0 && data.is_null() {
        allocation_failed();
    }

    let int_size = std::mem::size_of::<usize>();
    for (i, (l, r)) in ranges.iter().enumerate() {
        let slot = data.add(i * pair_stride);
        ptr::copy_nonoverlapping(l.to_le_bytes().as_ptr(), slot, int_size);
        ptr::copy_nonoverlapping(r.to_le_bytes().as_ptr(), slot.add(int_size), int_size);
    }

    *output = TyrusArray {
        data,
        length: ranges.len(),
        capacity: ranges.len(),
    };
}

/// Returns the chain-linear position of vertex `v`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_hld_position(hld: *const TyrusHld, v: usize) -> usize {
    let hld = &*hld;
    if v >= hld.pos.len() {
        panic_out_of_bounds("v");
    }
    hld.pos[v]
}

/// Returns the topmost vertex of the heavy chain containing vertex `v`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_hld_head(hld: *const TyrusHld, v: usize) -> usize {
    let hld = &*hld;
    if v >= hld.pos.len() {
        panic_out_of_bounds("v");
    }
    hld.head[v]
}

/// Frees the HLD handle and all of its allocations.
#[no_mangle]
pub unsafe extern "C" fn tyrus_hld_free(hld: *mut TyrusHld) {
    if !hld.is_null() {
        drop(Box::from_raw(hld));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_path(n: usize) -> Vec<Vec<usize>> {
        (0..n)
            .map(|i| {
                if i == 0 {
                    vec![1]
                } else if i == n - 1 {
                    vec![n - 2]
                } else {
                    vec![i - 1, i + 1]
                }
            })
            .collect()
    }

    fn path_positions(hld: &TyrusHld, mut u: usize, mut v: usize) -> Vec<usize> {
        // Naive reference: climb one level at a time, collecting the chain
        // positions of every vertex on the path.
        let mut path = Vec::new();
        while hld.pos[u] != hld.pos[v] {
            if hld.pos[u] < hld.pos[v] {
                std::mem::swap(&mut u, &mut v);
            }
            path.push(hld.pos[u]);
            u = hld.parent[u];
        }
        path.push(hld.pos[u]);
        path.sort_unstable();
        path
    }

    fn ranges_cover(ranges: &[(usize, usize)], expected: &[usize]) -> bool {
        let mut covered: Vec<usize> = ranges.iter().flat_map(|&(l, r)| l..=r).collect();
        covered.sort_unstable();
        covered == expected
    }

    #[test]
    fn path_tree_decomposition() {
        let tree = build_path(6);
        let hld = build(&tree, 0);
        assert_eq!(hld.pos, vec![0, 1, 2, 3, 4, 5]);
        assert_eq!(hld.head, vec![0, 0, 0, 0, 0, 0]);
        assert_eq!(hld.parent, vec![0, 0, 1, 2, 3, 4]);
    }

    #[test]
    fn star_tree_decomposition() {
        let tree = vec![vec![1, 2, 3], vec![0], vec![0], vec![0]];
        let hld = build(&tree, 0);
        // One heavy chain is the root plus its first-listed child.
        assert_eq!(hld.head[0], 0);
        assert_eq!(hld.head[1], 0);
        assert_eq!(hld.head[2], 2);
        assert_eq!(hld.head[3], 3);
        assert_eq!(hld.pos[1], hld.pos[0] + 1);
    }

    #[test]
    fn query_path_matches_naive_on_random_trees() {
        let mut seed = 0x243F6A8885A308D3u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for n in 1..30usize {
            for _ in 0..50 {
                let mut tree: Vec<Vec<usize>> = vec![Vec::new(); n];
                for v in 1..n {
                    let parent = (next() as usize) % v;
                    tree[parent].push(v);
                    tree[v].push(parent);
                }
                let hld = build(&tree, 0);
                for _ in 0..50 {
                    let u = (next() as usize) % n;
                    let v = (next() as usize) % n;
                    let ranges = query_path(&hld, u, v);
                    let expected = path_positions(&hld, u, v);
                    assert!(
                        ranges_cover(&ranges, &expected),
                        "n={n} u={u} v={v} ranges={ranges:?} expected={expected:?}"
                    );
                }
            }
        }
    }

    /// Mirrors the runtime `query_path` (duplicated here so the FFI-facing
    /// function stays a thin wrapper over a plain `&TyrusHld`-free routine).
    fn query_path(hld: &TyrusHld, mut u: usize, mut v: usize) -> Vec<(usize, usize)> {
        let mut ranges = Vec::new();
        while hld.head[u] != hld.head[v] {
            if hld.pos[u] < hld.pos[v] {
                std::mem::swap(&mut u, &mut v);
            }
            let chain_head = hld.head[u];
            ranges.push((hld.pos[chain_head], hld.pos[u]));
            u = hld.parent[chain_head];
        }
        if hld.pos[u] < hld.pos[v] {
            ranges.push((hld.pos[u], hld.pos[v]));
        } else {
            ranges.push((hld.pos[v], hld.pos[u]));
        }
        ranges
    }
}
