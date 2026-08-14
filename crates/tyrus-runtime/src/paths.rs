//! Path algorithm runtime for `tyrus:algorithm`.
//!
//! Implements the nine graph path algorithms: `bfs`, `dfs` and `iddfs`
//! (traversal order), `dijkstra` and `aStar` (shortest `[path, distance]`),
//! `bellmanFord` and `spfa` (single-source with negative weights, throwing the
//! dedicated `AlgorithmError` on a negative cycle) and `floydWarshall` and
//! `johnson` (all-pairs `i32?` matrices). Every algorithm accepts either the
//! plain array form (`usize[][]`, weighted `(usize, i32)[][]` or the `(i32?)[][]`
//! weight matrix) or a `Graph` handle, and both forms share index-based results
//! with `i32` distances.
//!
//! # FFI safety contract
//!
//! `*const TyrusArray` inputs are an array of rows: each row describes a slice
//! of the element representation (`usize` for unweighted rows, packed
//! `(usize, i32)` tuple slots for weighted rows — the compiler passes the
//! `tuple_stride`, but the field offsets are fixed at 0 and 8 — and nullable
//! `*const i32` pointers for the `(i32?)[][]` matrix form). `Graph` handles
//! must be live `TyrusGraph` allocations. Output `TyrusArray`s are freshly
//! allocated and owned by the caller, which frees the buffer with `free`.
//! `dijkstra`/`aStar` return a heap `PathResult` (or null when the destination
//! is unreachable) the caller owns, including the nested path array. On a
//! negative-weight cycle `bellmanFord`/`spfa`/`johnson` set the thread-local
//! `AlgorithmError` instead of panicking; the generated caller polls
//! `tyrus_algorithm_take_error` after every such dispatch.

use std::cell::Cell;
use std::collections::VecDeque;
use std::ffi::{c_char, c_void, CStr, CString};
use std::ptr;

use crate::{tyrus_panic, TyrusArray, TyrusGraph};

#[repr(C)]
pub struct TyrusTraversalInfo {
    pub start: usize,
    pub visit_order: TyrusArray,
    pub visited_count: usize,
    pub examined_edges: usize,
    pub max_frontier_size: usize,
    pub max_depth: usize,
}

#[repr(C)]
pub struct TyrusIddfsInfo {
    pub start: usize,
    pub visit_order: TyrusArray,
    pub visited_count: usize,
    pub examined_edges: usize,
    pub max_frontier_size: usize,
    pub max_depth: usize,
    pub depth_limits_tried: TyrusArray,
    pub iterations: usize,
}

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
}

fn panic_out_of_bounds(what: &str) -> ! {
    let message = CString::new(format!("tyrus runtime error: {what} is out of bounds")).unwrap();
    unsafe { tyrus_panic(message.as_ptr()) }
}

fn allocation_failed() -> ! {
    unsafe { crate::tyrus_panic(c"tyrus runtime error: path algorithm allocation failed".as_ptr()) }
}

/// Marks a recoverable algorithm failure (a negative-weight cycle).
#[derive(Debug)]
struct NegativeCycle;

// ─── Dedicated `AlgorithmError` ───
//
// `bellmanFord`/`spfa`/`johnson` detect a negative-weight cycle and set a
// thread-local "last error" instead of aborting; `code` and `message` are
// `&'static CStr` literals the caller may retain but never frees.

thread_local! {
    static LAST_ALGORITHM_ERROR: Cell<Option<(&'static CStr, &'static CStr)>> = const {
        Cell::new(None)
    };
}

fn set_algorithm_error(code: &'static CStr, message: &'static CStr) {
    LAST_ALGORITHM_ERROR.with(|slot| slot.set(Some((code, message))));
}

/// Field layout mirrors `AlgorithmError` (`crates/tyrus-core/src/algorithm.rs`):
/// `code` and `message`, each a pointer into immutable process-lifetime
/// storage that the generated caller may retain but must not free.
#[repr(C)]
pub struct AlgorithmErrorTaken {
    pub code: *mut c_char,
    pub message: *mut c_char,
}

/// Consumes the current thread's pending algorithm error, if any, filling
/// `out`; `out` is left untouched when nothing is pending. The caller checks
/// `out->code` for null rather than any return value.
///
/// # Safety
///
/// `out` must point at a writable, zeroed `AlgorithmErrorTaken`, or be null
/// (the error is still consumed either way).
#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_take_error(out: *mut AlgorithmErrorTaken) {
    LAST_ALGORITHM_ERROR.with(|slot| match slot.take() {
        Some((code, message)) => {
            if !out.is_null() {
                unsafe {
                    (*out).code = code.as_ptr().cast_mut();
                    (*out).message = message.as_ptr().cast_mut();
                }
            }
        }
        None => {}
    })
}

// ─── Core algorithms ───

/// Breadth-first traversal starting at `start`; returns the visit order.
fn bfs(adj: &[Vec<usize>], start: usize) -> Vec<usize> {
    let n = adj.len();
    if start >= n {
        panic_out_of_bounds("start");
    }
    let mut visited = vec![false; n];
    let mut queue = VecDeque::new();
    let mut order = Vec::new();
    visited[start] = true;
    queue.push_back(start);
    while let Some(u) = queue.pop_front() {
        order.push(u);
        for &v in &adj[u] {
            if !visited[v] {
                visited[v] = true;
                queue.push_back(v);
            }
        }
    }
    order
}

fn bfs_info(adj: &[Vec<usize>], start: usize) -> (Vec<usize>, usize, usize, usize) {
    let n = adj.len();
    if start >= n {
        panic_out_of_bounds("start");
    }
    let (mut visited, mut queue, mut order, mut depths) =
        (vec![false; n], VecDeque::new(), Vec::new(), vec![0usize; n]);
    let (mut examined, mut max_frontier, mut max_depth) = (0, 1, 0);
    visited[start] = true;
    queue.push_back(start);
    while let Some(u) = queue.pop_front() {
        order.push(u);
        for &v in &adj[u] {
            examined += 1;
            if !visited[v] {
                visited[v] = true;
                depths[v] = depths[u] + 1;
                max_depth = max_depth.max(depths[v]);
                queue.push_back(v);
                max_frontier = max_frontier.max(queue.len());
            }
        }
    }
    (order, examined, max_frontier, max_depth)
}

/// Iterative depth-first traversal starting at `start`; returns the visit
/// order (neighbors pushed in reverse, mirroring a recursive DFS).
fn dfs(adj: &[Vec<usize>], start: usize) -> Vec<usize> {
    let n = adj.len();
    if start >= n {
        panic_out_of_bounds("start");
    }
    let mut visited = vec![false; n];
    let mut stack = vec![start];
    let mut order = Vec::new();
    while let Some(u) = stack.pop() {
        if !visited[u] {
            visited[u] = true;
            order.push(u);
            for &v in adj[u].iter().rev() {
                if !visited[v] {
                    stack.push(v);
                }
            }
        }
    }
    order
}

fn dfs_info(adj: &[Vec<usize>], start: usize) -> (Vec<usize>, usize, usize, usize) {
    let n = adj.len();
    if start >= n {
        panic_out_of_bounds("start");
    }
    let (mut visited, mut stack, mut order) = (vec![false; n], vec![(start, 0usize)], Vec::new());
    let (mut examined, mut max_frontier, mut max_depth) = (0, 1, 0);
    while let Some((u, depth)) = stack.pop() {
        if !visited[u] {
            visited[u] = true;
            order.push(u);
            max_depth = max_depth.max(depth);
            for &v in adj[u].iter().rev() {
                examined += 1;
                if !visited[v] {
                    stack.push((v, depth + 1));
                    max_frontier = max_frontier.max(stack.len());
                }
            }
        }
    }
    (order, examined, max_frontier, max_depth)
}

/// Iterative-deepening search up to `max_depth`: repeats a depth-limited DFS
/// with growing depth limits, recording the order in which vertices are first
/// reached within the limit.
fn iddfs(adj: &[Vec<usize>], start: usize, max_depth: usize) -> Vec<usize> {
    let n = adj.len();
    if start >= n {
        panic_out_of_bounds("start");
    }
    let mut recorded = vec![false; n];
    let mut order = Vec::new();
    let mut depth_limit = 0usize;
    while order.len() < n && depth_limit <= max_depth {
        let mut pass_seen = vec![false; n];
        let mut stack = vec![(start, 0usize)];
        while let Some((u, depth)) = stack.pop() {
            if pass_seen[u] {
                continue;
            }
            pass_seen[u] = true;
            if !recorded[u] {
                recorded[u] = true;
                order.push(u);
            }
            if depth < depth_limit {
                for &v in adj[u].iter().rev() {
                    if !pass_seen[v] {
                        stack.push((v, depth + 1));
                    }
                }
            }
        }
        depth_limit += 1;
    }
    order
}

fn iddfs_info(
    adj: &[Vec<usize>],
    start: usize,
    max_depth: usize,
) -> (Vec<usize>, usize, usize, usize, Vec<usize>) {
    let n = adj.len();
    if start >= n {
        panic_out_of_bounds("start");
    }
    let (mut recorded, mut order, mut limits) = (vec![false; n], Vec::new(), Vec::new());
    let (mut examined, mut max_frontier, mut observed_depth) = (0, 0, 0);
    for limit in 0..=max_depth {
        limits.push(limit);
        let mut seen = vec![false; n];
        let mut stack = vec![(start, 0usize)];
        max_frontier = max_frontier.max(1);
        while let Some((u, depth)) = stack.pop() {
            if seen[u] {
                continue;
            }
            seen[u] = true;
            observed_depth = observed_depth.max(depth);
            if !recorded[u] {
                recorded[u] = true;
                order.push(u);
            }
            if depth < limit {
                for &v in adj[u].iter().rev() {
                    examined += 1;
                    if !seen[v] {
                        stack.push((v, depth + 1));
                        max_frontier = max_frontier.max(stack.len());
                    }
                }
            }
        }
        if order.len() == n {
            break;
        }
    }
    (order, examined, max_frontier, observed_depth, limits)
}

/// Dijkstra's shortest path from `start` to `end` over non-negative weights;
/// `None` when `end` is unreachable.
fn dijkstra(adj: &[Vec<(usize, i32)>], start: usize, end: usize) -> Option<(Vec<usize>, i32)> {
    let n = adj.len();
    if start >= n {
        panic_out_of_bounds("start");
    }
    if end >= n {
        panic_out_of_bounds("end");
    }
    let mut dist = vec![i32::MAX; n];
    let mut prev = vec![None; n];
    let mut heap = std::collections::BinaryHeap::new();
    dist[start] = 0;
    heap.push(std::cmp::Reverse((0i32, start)));
    while let Some(std::cmp::Reverse((d, u))) = heap.pop() {
        if d > dist[u] {
            continue;
        }
        if u == end {
            let mut path = Vec::new();
            let mut cur = end;
            while let Some(p) = prev[cur] {
                path.push(cur);
                cur = p;
            }
            path.push(start);
            path.reverse();
            return Some((path, d));
        }
        for &(v, w) in &adj[u] {
            let nd = d + w;
            if nd < dist[v] {
                dist[v] = nd;
                prev[v] = Some(u);
                heap.push(std::cmp::Reverse((nd, v)));
            }
        }
    }
    None
}

/// A* search with the admissible heuristic `h` (estimated distance from each
/// vertex to the goal); identical to Dijkstra when `h` is all zeros.
fn a_star(
    adj: &[Vec<(usize, i32)>],
    start: usize,
    end: usize,
    h: &[i32],
) -> Option<(Vec<usize>, i32)> {
    let n = adj.len();
    if start >= n {
        panic_out_of_bounds("start");
    }
    if end >= n {
        panic_out_of_bounds("end");
    }
    let h = if h.len() >= n {
        h
    } else {
        // The heuristic may be shorter than the graph; missing entries are 0.
        if n == 0 {
            return None;
        }
        let mut owned = vec![0i32; n];
        owned[..h.len()].copy_from_slice(h);
        return a_star_with_owned_h(adj, start, end, &owned);
    };
    let mut dist = vec![i32::MAX; n];
    let mut prev = vec![None; n];
    let mut heap = std::collections::BinaryHeap::new();
    dist[start] = 0;
    heap.push(std::cmp::Reverse((h[start], 0i32, start)));
    while let Some(std::cmp::Reverse((_f, d, u))) = heap.pop() {
        if d > dist[u] {
            continue;
        }
        if u == end {
            let mut path = Vec::new();
            let mut cur = end;
            while let Some(p) = prev[cur] {
                path.push(cur);
                cur = p;
            }
            path.push(start);
            path.reverse();
            return Some((path, d));
        }
        for &(v, w) in &adj[u] {
            let nd = d + w;
            if nd < dist[v] {
                dist[v] = nd;
                prev[v] = Some(u);
                heap.push(std::cmp::Reverse((nd + h[v], nd, v)));
            }
        }
    }
    None
}

fn a_star_with_owned_h(
    adj: &[Vec<(usize, i32)>],
    start: usize,
    end: usize,
    h: &[i32],
) -> Option<(Vec<usize>, i32)> {
    let n = adj.len();
    let mut dist = vec![i32::MAX; n];
    let mut prev = vec![None; n];
    let mut heap = std::collections::BinaryHeap::new();
    dist[start] = 0;
    heap.push(std::cmp::Reverse((h[start], 0i32, start)));
    while let Some(std::cmp::Reverse((_f, d, u))) = heap.pop() {
        if d > dist[u] {
            continue;
        }
        if u == end {
            let mut path = Vec::new();
            let mut cur = end;
            while let Some(p) = prev[cur] {
                path.push(cur);
                cur = p;
            }
            path.push(start);
            path.reverse();
            return Some((path, d));
        }
        for &(v, w) in &adj[u] {
            let nd = d + w;
            if nd < dist[v] {
                dist[v] = nd;
                prev[v] = Some(u);
                heap.push(std::cmp::Reverse((nd + h[v], nd, v)));
            }
        }
    }
    None
}

/// Bellman-Ford single-source distances over possibly negative weights;
/// `Err(NegativeCycle)` when a negative-weight cycle is reachable.
fn bellman_ford(
    adj: &[Vec<(usize, i32)>],
    start: usize,
) -> Result<(Vec<i32>, Vec<Option<usize>>), NegativeCycle> {
    let n = adj.len();
    if start >= n {
        panic_out_of_bounds("start");
    }
    let mut dist = vec![i32::MAX; n];
    let mut prev = vec![None; n];
    dist[start] = 0;
    for _ in 0..n.saturating_sub(1) {
        let mut relaxed = false;
        for u in 0..n {
            if dist[u] == i32::MAX {
                continue;
            }
            for &(v, w) in &adj[u] {
                let nd = dist[u] + w;
                if nd < dist[v] {
                    dist[v] = nd;
                    prev[v] = Some(u);
                    relaxed = true;
                }
            }
        }
        if !relaxed {
            break;
        }
    }
    for u in 0..n {
        if dist[u] == i32::MAX {
            continue;
        }
        for &(v, w) in &adj[u] {
            if dist[u] + w < dist[v] {
                return Err(NegativeCycle);
            }
        }
    }
    Ok((dist, prev))
}

/// SPFA: a queue-based Bellman-Ford. `Err(NegativeCycle)` when a negative
/// cycle is reachable (a vertex is dequeued more than `n` times).
fn spfa(
    adj: &[Vec<(usize, i32)>],
    start: usize,
) -> Result<(Vec<i32>, Vec<Option<usize>>), NegativeCycle> {
    let n = adj.len();
    if start >= n {
        panic_out_of_bounds("start");
    }
    let mut dist = vec![i32::MAX; n];
    let mut prev = vec![None; n];
    let mut in_queue = vec![false; n];
    let mut count = vec![0usize; n];
    let mut queue = VecDeque::new();
    dist[start] = 0;
    queue.push_back(start);
    in_queue[start] = true;
    count[start] = 1;
    while let Some(u) = queue.pop_front() {
        in_queue[u] = false;
        for &(v, w) in &adj[u] {
            let nd = dist[u] + w;
            if nd < dist[v] {
                dist[v] = nd;
                prev[v] = Some(u);
                if !in_queue[v] {
                    queue.push_back(v);
                    in_queue[v] = true;
                    count[v] += 1;
                    if count[v] > n {
                        return Err(NegativeCycle);
                    }
                }
            }
        }
    }
    Ok((dist, prev))
}

/// Floyd-Warshall all-pairs shortest paths over a weight matrix where `None`
/// marks an absent edge. Returns the same shape with the shortest distances.
fn floyd_warshall(adj: &[Vec<Option<i32>>]) -> Vec<Vec<Option<i32>>> {
    let n = adj.len();
    let mut dist = adj.to_vec();
    for k in 0..n {
        for i in 0..n {
            let Some(dik) = dist[i][k] else {
                continue;
            };
            for j in 0..n {
                let Some(dkj) = dist[k][j] else {
                    continue;
                };
                let via_k = dik + dkj;
                dist[i][j] = Some(match dist[i][j] {
                    Some(dij) if dij < via_k => dij,
                    _ => via_k,
                });
            }
        }
    }
    dist
}

/// Johnson's all-pairs shortest paths for sparse graphs: Bellman-Ford with a
/// zero-weight super source, reweighting, then Dijkstra from every vertex.
fn johnson(adj: &[Vec<(usize, i32)>]) -> Result<Vec<Vec<Option<i32>>>, NegativeCycle> {
    let n = adj.len();
    let mut edges = Vec::new();
    for (u, neighbors) in adj.iter().enumerate() {
        for &(v, w) in neighbors {
            edges.push((u, v, w));
        }
    }
    let mut aug_edges = edges.clone();
    for v in 0..n {
        aug_edges.push((n, v, 0));
    }
    let (h, _) = bellman_ford_from_edges(&aug_edges, n + 1, n)?;
    let reweighted: Vec<(usize, usize, i32)> = edges
        .iter()
        .map(|&(u, v, w)| (u, v, w + h[u] - h[v]))
        .collect();
    let mut result = vec![vec![None; n]; n];
    for s in 0..n {
        let mut d = vec![i32::MAX; n];
        d[s] = 0;
        let mut heap = std::collections::BinaryHeap::new();
        heap.push(std::cmp::Reverse((0i32, s)));
        while let Some(std::cmp::Reverse((du, u))) = heap.pop() {
            if du > d[u] {
                continue;
            }
            for &(_x, v, w) in reweighted.iter().filter(|&&(x, _, _)| x == u) {
                let nd = du + w;
                if nd < d[v] {
                    d[v] = nd;
                    heap.push(std::cmp::Reverse((nd, v)));
                }
            }
        }
        for v in 0..n {
            if d[v] < i32::MAX {
                result[s][v] = Some(d[v] - h[s] + h[v]);
            }
        }
    }
    Ok(result)
}

/// Bellman-Ford over an explicit edge list `(u, v, w)` with `n` vertices.
fn bellman_ford_from_edges(
    edges: &[(usize, usize, i32)],
    n: usize,
    start: usize,
) -> Result<(Vec<i32>, Vec<Option<usize>>), NegativeCycle> {
    let mut dist = vec![i32::MAX; n];
    let mut prev = vec![None; n];
    dist[start] = 0;
    for _ in 0..n.saturating_sub(1) {
        let mut relaxed = false;
        for &(u, v, w) in edges {
            if dist[u] != i32::MAX && dist[u] + w < dist[v] {
                dist[v] = dist[u] + w;
                prev[v] = Some(u);
                relaxed = true;
            }
        }
        if !relaxed {
            break;
        }
    }
    for &(u, v, w) in edges {
        if dist[u] != i32::MAX && dist[u] + w < dist[v] {
            return Err(NegativeCycle);
        }
    }
    Ok((dist, prev))
}

// ─── Input reading ───

/// Reads an unweighted adjacency list: `rows[i]` is a slice of `usize`.
///
/// # Safety
///
/// `rows` must be `adj_length` readable `TyrusArray`s whose `data` slices
/// describe `usize` values.
unsafe fn read_unweighted_adjacency(rows: &[TyrusArray]) -> Vec<Vec<usize>> {
    let mut adjacency = Vec::with_capacity(rows.len());
    for row in rows {
        let mut neighbors = Vec::with_capacity(row.length);
        if !row.data.is_null() {
            let values =
                unsafe { std::slice::from_raw_parts(row.data.cast::<usize>(), row.length) };
            neighbors.extend_from_slice(values);
        }
        adjacency.push(neighbors);
    }
    adjacency
}

/// Reads a weighted adjacency list: `rows[i]` is a slice of packed `(usize,
/// i32)` tuple slots (field offsets 0 and 8).
///
/// # Safety
///
/// `rows` must be `adj_length` readable `TyrusArray`s whose `data` slices hold
/// at least `row.length` `tuple_stride`-byte tuple slots.
unsafe fn read_weighted_adjacency(
    rows: &[TyrusArray],
    tuple_stride: usize,
) -> Vec<Vec<(usize, i32)>> {
    let mut adjacency = Vec::with_capacity(rows.len());
    for row in rows {
        let mut neighbors = Vec::with_capacity(row.length);
        if !row.data.is_null() {
            for i in 0..row.length {
                let slot = unsafe { row.data.add(i * tuple_stride) };
                let to = unsafe { ptr::read_unaligned(slot.cast::<usize>()) };
                let weight = unsafe { ptr::read_unaligned(slot.add(8).cast::<i32>()) };
                neighbors.push((to, weight));
            }
        }
        adjacency.push(neighbors);
    }
    adjacency
}

/// Reads a weight matrix: each row is a slice of nullable `*const i32`.
///
/// # Safety
///
/// `rows` must be `matrix_length` readable `TyrusArray`s whose `data` slices
/// hold `row.length` nullable `i32` pointers.
unsafe fn read_weight_matrix(rows: &[TyrusArray]) -> Vec<Vec<Option<i32>>> {
    let mut matrix = Vec::with_capacity(rows.len());
    for row in rows {
        let mut values = Vec::with_capacity(row.length);
        if !row.data.is_null() {
            let slots =
                unsafe { std::slice::from_raw_parts(row.data.cast::<*const i32>(), row.length) };
            for &slot in slots {
                if slot.is_null() {
                    values.push(None);
                } else {
                    values.push(Some(unsafe { *slot }));
                }
            }
        }
        matrix.push(values);
    }
    matrix
}

/// Reads the Graph handle's adjacency for the unweighted algorithms.
fn graph_unweighted_adjacency(graph: &TyrusGraph) -> Vec<Vec<usize>> {
    graph
        .adjacency()
        .iter()
        .map(|neighbors| neighbors.iter().map(|edge| edge.to).collect())
        .collect()
}

/// Reads the Graph handle's adjacency for the weighted algorithms.
fn graph_weighted_adjacency(graph: &TyrusGraph) -> Vec<Vec<(usize, i32)>> {
    graph
        .adjacency()
        .iter()
        .map(|neighbors| {
            neighbors
                .iter()
                .map(|edge| (edge.to, graph.weight_as_i32(&edge.weight)))
                .collect()
        })
        .collect()
}

/// Reads the Graph handle as a weight matrix for `floydWarshall`.
fn graph_weight_matrix(graph: &TyrusGraph) -> Vec<Vec<Option<i32>>> {
    let n = graph.node_count();
    let mut matrix = vec![vec![None; n]; n];
    for (u, neighbors) in graph.adjacency().iter().enumerate() {
        for edge in neighbors {
            matrix[u][edge.to] = Some(graph.weight_as_i32(&edge.weight));
        }
    }
    matrix
}

// ─── Output writing ───

/// Fills `output` with a fresh array of `usize` values the caller owns.
///
/// # Safety
///
/// `output` must point at a writable `TyrusArray`.
unsafe fn fill_usize_array(output: *mut TyrusArray, values: &[usize]) {
    let Some(output) = (unsafe { output.as_mut() }) else {
        return;
    };
    let data = if values.is_empty() {
        ptr::null_mut()
    } else {
        unsafe { malloc(values.len() * std::mem::size_of::<usize>()).cast::<u8>() }
    };
    if !values.is_empty() && data.is_null() {
        allocation_failed();
    }
    if !values.is_empty() {
        unsafe {
            ptr::copy_nonoverlapping(
                values.as_ptr().cast::<u8>(),
                data,
                values.len() * std::mem::size_of::<usize>(),
            );
        }
    }
    *output = TyrusArray {
        data,
        length: values.len(),
        capacity: values.len(),
    };
}

/// Fills `output` with a fresh array of `i32` values the caller owns.
///
/// # Safety
///
/// `output` must point at a writable `TyrusArray`.
unsafe fn fill_i32_array(output: *mut TyrusArray, values: &[i32]) {
    let Some(output) = (unsafe { output.as_mut() }) else {
        return;
    };
    let data = if values.is_empty() {
        ptr::null_mut()
    } else {
        unsafe { malloc(values.len() * std::mem::size_of::<i32>()).cast::<u8>() }
    };
    if !values.is_empty() && data.is_null() {
        allocation_failed();
    }
    if !values.is_empty() {
        unsafe {
            ptr::copy_nonoverlapping(
                values.as_ptr().cast::<u8>(),
                data,
                values.len() * std::mem::size_of::<i32>(),
            );
        }
    }
    *output = TyrusArray {
        data,
        length: values.len(),
        capacity: values.len(),
    };
}

/// Fills `output` with a fresh array of nullable `usize` values (absence is a
/// null element slot). Absence is written as a null pointer the caller can
/// retain but must not free; present slots are freshly allocated.
///
/// # Safety
///
/// `output` must point at a writable `TyrusArray`.
unsafe fn fill_optional_usize_array(output: *mut TyrusArray, values: &[Option<usize>]) {
    let Some(output) = (unsafe { output.as_mut() }) else {
        return;
    };
    let ptr_size = std::mem::size_of::<*const usize>();
    let data = if values.is_empty() {
        ptr::null_mut()
    } else {
        unsafe { malloc(values.len() * ptr_size).cast::<u8>() }
    };
    if !values.is_empty() && data.is_null() {
        allocation_failed();
    }
    let slots = if values.is_empty() {
        &mut []
    } else {
        unsafe { std::slice::from_raw_parts_mut(data.cast::<*mut usize>(), values.len()) }
    };
    for (index, value) in values.iter().enumerate() {
        match value {
            Some(present) => {
                let slot = unsafe { malloc(std::mem::size_of::<usize>()) }.cast::<usize>();
                if slot.is_null() {
                    allocation_failed();
                }
                unsafe { *slot = *present };
                slots[index] = slot;
            }
            None => slots[index] = ptr::null_mut(),
        }
    }
    *output = TyrusArray {
        data,
        length: values.len(),
        capacity: values.len(),
    };
}

/// Fills `output` with a fresh matrix: each row is a `TyrusArray` of nullable
/// `i32` pointers. Present entries get freshly allocated slots; absent rows
/// and entries are null. The caller owns the row array, every row buffer and
/// every present slot.
///
/// # Safety
///
/// `output` must point at a writable `TyrusArray`.
unsafe fn fill_optional_matrix(output: *mut TyrusArray, matrix: &[Vec<Option<i32>>]) {
    let Some(output) = (unsafe { output.as_mut() }) else {
        return;
    };
    let row_count = matrix.len();
    let row_struct_size = std::mem::size_of::<TyrusArray>();
    let ptr_size = std::mem::size_of::<*const i32>();
    let rows_data = if row_count == 0 {
        ptr::null_mut()
    } else {
        unsafe { malloc(row_count * row_struct_size).cast::<u8>() }
    };
    if row_count > 0 && rows_data.is_null() {
        allocation_failed();
    }
    let rows = if row_count == 0 {
        &mut []
    } else {
        unsafe { std::slice::from_raw_parts_mut(rows_data.cast::<TyrusArray>(), row_count) }
    };
    for (row_index, row_values) in matrix.iter().enumerate() {
        let length = row_values.len();
        let data = if length == 0 {
            ptr::null_mut()
        } else {
            unsafe { malloc(length * ptr_size).cast::<u8>() }
        };
        if length > 0 && data.is_null() {
            allocation_failed();
        }
        let slots = if length == 0 {
            &mut []
        } else {
            unsafe { std::slice::from_raw_parts_mut(data.cast::<*mut i32>(), length) }
        };
        for (column, value) in row_values.iter().enumerate() {
            match value {
                Some(present) => {
                    let slot = unsafe { malloc(std::mem::size_of::<i32>()) }.cast::<i32>();
                    if slot.is_null() {
                        allocation_failed();
                    }
                    unsafe { *slot = *present };
                    slots[column] = slot;
                }
                None => slots[column] = ptr::null_mut(),
            }
        }
        rows[row_index] = TyrusArray {
            data,
            length,
            capacity: length,
        };
    }
    *output = TyrusArray {
        data: rows_data,
        length: row_count,
        capacity: row_count,
    };
}

/// A `[usize[], i32]` result — the shortest path and its total weight — as a
/// heap allocation the caller owns (null pointer stands for absence).
#[repr(C)]
pub struct PathResult {
    pub path: TyrusArray,
    pub distance: i32,
}

// ─── Unweighted traversal ABI ───

/// `bfs(adj, start) -> usize[]` over the array form.
///
/// # Safety
///
/// `adj_data` must be `adj_length` readable `TyrusArray` rows; `output` must
/// be writable.
#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_bfs(
    adj_data: *const TyrusArray,
    adj_length: usize,
    start: usize,
    output: *mut TyrusArray,
) {
    let rows = unsafe { std::slice::from_raw_parts(adj_data, adj_length) };
    let adjacency = unsafe { read_unweighted_adjacency(rows) };
    let order = bfs(&adjacency, start);
    unsafe { fill_usize_array(output, &order) };
}

/// `bfs(g, start) -> usize[]` over a `Graph` handle.
///
/// # Safety
///
/// `graph` must be a live `TyrusGraph`; `output` must be writable.
#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_bfs_graph(
    graph: *const TyrusGraph,
    start: usize,
    output: *mut TyrusArray,
) {
    let graph = unsafe { graph.as_ref() }.expect("tyrus runtime error: null Graph handle");
    let adjacency = graph_unweighted_adjacency(graph);
    let order = bfs(&adjacency, start);
    unsafe { fill_usize_array(output, &order) };
}

unsafe fn fill_traversal_info(
    output: *mut TyrusTraversalInfo,
    start: usize,
    result: (Vec<usize>, usize, usize, usize),
) {
    let Some(output) = output.as_mut() else {
        return;
    };
    let (order, examined_edges, max_frontier_size, max_depth) = result;
    let mut visit_order = TyrusArray {
        data: ptr::null_mut(),
        length: 0,
        capacity: 0,
    };
    fill_usize_array(&mut visit_order, &order);
    *output = TyrusTraversalInfo {
        start,
        visit_order,
        visited_count: order.len(),
        examined_edges,
        max_frontier_size,
        max_depth,
    };
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_bfs_info(
    adj_data: *const TyrusArray,
    adj_length: usize,
    start: usize,
    output: *mut TyrusTraversalInfo,
) {
    let adjacency = read_unweighted_adjacency(std::slice::from_raw_parts(adj_data, adj_length));
    fill_traversal_info(output, start, bfs_info(&adjacency, start));
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_bfs_info_graph(
    graph: *const TyrusGraph,
    start: usize,
    output: *mut TyrusTraversalInfo,
) {
    let adjacency = graph_unweighted_adjacency(
        graph
            .as_ref()
            .expect("tyrus runtime error: null Graph handle"),
    );
    fill_traversal_info(output, start, bfs_info(&adjacency, start));
}

/// `dfs(adj, start) -> usize[]` over the array form.
///
/// # Safety
///
/// `adj_data` must be `adj_length` readable `TyrusArray` rows; `output` must
/// be writable.
#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_dfs(
    adj_data: *const TyrusArray,
    adj_length: usize,
    start: usize,
    output: *mut TyrusArray,
) {
    let rows = unsafe { std::slice::from_raw_parts(adj_data, adj_length) };
    let adjacency = unsafe { read_unweighted_adjacency(rows) };
    let order = dfs(&adjacency, start);
    unsafe { fill_usize_array(output, &order) };
}

/// `dfs(g, start) -> usize[]` over a `Graph` handle.
///
/// # Safety
///
/// `graph` must be a live `TyrusGraph`; `output` must be writable.
#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_dfs_graph(
    graph: *const TyrusGraph,
    start: usize,
    output: *mut TyrusArray,
) {
    let graph = unsafe { graph.as_ref() }.expect("tyrus runtime error: null Graph handle");
    let adjacency = graph_unweighted_adjacency(graph);
    let order = dfs(&adjacency, start);
    unsafe { fill_usize_array(output, &order) };
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_dfs_info(
    adj_data: *const TyrusArray,
    adj_length: usize,
    start: usize,
    output: *mut TyrusTraversalInfo,
) {
    let adjacency = read_unweighted_adjacency(std::slice::from_raw_parts(adj_data, adj_length));
    fill_traversal_info(output, start, dfs_info(&adjacency, start));
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_dfs_info_graph(
    graph: *const TyrusGraph,
    start: usize,
    output: *mut TyrusTraversalInfo,
) {
    let adjacency = graph_unweighted_adjacency(
        graph
            .as_ref()
            .expect("tyrus runtime error: null Graph handle"),
    );
    fill_traversal_info(output, start, dfs_info(&adjacency, start));
}

/// `iddfs(adj, start, maxDepth) -> usize[]` over the array form.
///
/// # Safety
///
/// `adj_data` must be `adj_length` readable `TyrusArray` rows; `output` must
/// be writable.
#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_iddfs(
    adj_data: *const TyrusArray,
    adj_length: usize,
    start: usize,
    max_depth: usize,
    output: *mut TyrusArray,
) {
    let rows = unsafe { std::slice::from_raw_parts(adj_data, adj_length) };
    let adjacency = unsafe { read_unweighted_adjacency(rows) };
    let order = iddfs(&adjacency, start, max_depth);
    unsafe { fill_usize_array(output, &order) };
}

/// `iddfs(g, start, maxDepth) -> usize[]` over a `Graph` handle.
///
/// # Safety
///
/// `graph` must be a live `TyrusGraph`; `output` must be writable.
#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_iddfs_graph(
    graph: *const TyrusGraph,
    start: usize,
    max_depth: usize,
    output: *mut TyrusArray,
) {
    let graph = unsafe { graph.as_ref() }.expect("tyrus runtime error: null Graph handle");
    let adjacency = graph_unweighted_adjacency(graph);
    let order = iddfs(&adjacency, start, max_depth);
    unsafe { fill_usize_array(output, &order) };
}

unsafe fn fill_iddfs_info(
    output: *mut TyrusIddfsInfo,
    start: usize,
    result: (Vec<usize>, usize, usize, usize, Vec<usize>),
) {
    let Some(output) = output.as_mut() else {
        return;
    };
    let (order, examined_edges, max_frontier_size, max_depth, limits) = result;
    let (mut visit_order, mut depth_limits_tried) = (
        TyrusArray {
            data: ptr::null_mut(),
            length: 0,
            capacity: 0,
        },
        TyrusArray {
            data: ptr::null_mut(),
            length: 0,
            capacity: 0,
        },
    );
    fill_usize_array(&mut visit_order, &order);
    fill_usize_array(&mut depth_limits_tried, &limits);
    *output = TyrusIddfsInfo {
        start,
        visit_order,
        visited_count: order.len(),
        examined_edges,
        max_frontier_size,
        max_depth,
        depth_limits_tried,
        iterations: limits.len(),
    };
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_iddfs_info(
    adj_data: *const TyrusArray,
    adj_length: usize,
    start: usize,
    max_depth: usize,
    output: *mut TyrusIddfsInfo,
) {
    let adjacency = read_unweighted_adjacency(std::slice::from_raw_parts(adj_data, adj_length));
    fill_iddfs_info(output, start, iddfs_info(&adjacency, start, max_depth));
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_iddfs_info_graph(
    graph: *const TyrusGraph,
    start: usize,
    max_depth: usize,
    output: *mut TyrusIddfsInfo,
) {
    let adjacency = graph_unweighted_adjacency(
        graph
            .as_ref()
            .expect("tyrus runtime error: null Graph handle"),
    );
    fill_iddfs_info(output, start, iddfs_info(&adjacency, start, max_depth));
}

// ─── Shortest-path ABI ───

/// `dijkstra(adj, start, end) -> [usize[], i32]?` over the array form.
///
/// # Safety
///
/// `adj_data` must be `adj_length` readable `TyrusArray` rows whose elements
/// are packed `(usize, i32)` tuple slots of `tuple_stride` bytes.
#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_dijkstra(
    adj_data: *const TyrusArray,
    adj_length: usize,
    tuple_stride: usize,
    start: usize,
    end: usize,
) -> *mut PathResult {
    let rows = unsafe { std::slice::from_raw_parts(adj_data, adj_length) };
    let adjacency = unsafe { read_weighted_adjacency(rows, tuple_stride) };
    path_result(dijkstra(&adjacency, start, end))
}

/// `dijkstra(g, start, end) -> [usize[], i32]?` over a `Graph` handle.
///
/// # Safety
///
/// `graph` must be a live `TyrusGraph`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_dijkstra_graph(
    graph: *const TyrusGraph,
    start: usize,
    end: usize,
) -> *mut PathResult {
    let graph = unsafe { graph.as_ref() }.expect("tyrus runtime error: null Graph handle");
    let adjacency = graph_weighted_adjacency(graph);
    path_result(dijkstra(&adjacency, start, end))
}

/// `aStar(adj, start, end, h) -> [usize[], i32]?` over the array form.
///
/// # Safety
///
/// `adj_data` must be `adj_length` readable `TyrusArray` rows whose elements
/// are packed `(usize, i32)` tuple slots of `tuple_stride` bytes; `h_data`
/// must be `h_length` readable `i32` values.
#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_a_star(
    adj_data: *const TyrusArray,
    adj_length: usize,
    tuple_stride: usize,
    start: usize,
    end: usize,
    h_data: *const i32,
    h_length: usize,
) -> *mut PathResult {
    let rows = unsafe { std::slice::from_raw_parts(adj_data, adj_length) };
    let adjacency = unsafe { read_weighted_adjacency(rows, tuple_stride) };
    let h = unsafe { std::slice::from_raw_parts(h_data, h_length) };
    path_result(a_star(&adjacency, start, end, h))
}

/// `aStar(g, start, end, h) -> [usize[], i32]?` over a `Graph` handle.
///
/// # Safety
///
/// `graph` must be a live `TyrusGraph`; `h_data` must be `h_length` readable
/// `i32` values.
#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_a_star_graph(
    graph: *const TyrusGraph,
    start: usize,
    end: usize,
    h_data: *const i32,
    h_length: usize,
) -> *mut PathResult {
    let graph = unsafe { graph.as_ref() }.expect("tyrus runtime error: null Graph handle");
    let adjacency = graph_weighted_adjacency(graph);
    let h = unsafe { std::slice::from_raw_parts(h_data, h_length) };
    path_result(a_star(&adjacency, start, end, h))
}

/// Turns a shortest-path result into a heap `PathResult` (or null when the
/// destination is unreachable).
fn path_result(found: Option<(Vec<usize>, i32)>) -> *mut PathResult {
    match found {
        Some((path, distance)) => {
            let mut result = Box::new(PathResult {
                path: TyrusArray {
                    data: ptr::null_mut(),
                    length: 0,
                    capacity: 0,
                },
                distance,
            });
            // Safety: `path` is a local vec we still own; fill the nested array
            // before the box is handed to the caller.
            unsafe { fill_usize_array(&mut result.path, &path) };
            Box::into_raw(result)
        }
        None => ptr::null_mut(),
    }
}

// ─── Negative-weight ABI ───

/// `bellmanFord(adj, start) -> [i32[], usize?[]]` over the array form; on a
/// negative-weight cycle sets the pending `AlgorithmError` instead.
///
/// # Safety
///
/// `adj_data` must be `adj_length` readable `TyrusArray` rows whose elements
/// are packed `(usize, i32)` tuple slots of `tuple_stride` bytes; both outputs
/// must be writable.
#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_bellman_ford(
    adj_data: *const TyrusArray,
    adj_length: usize,
    tuple_stride: usize,
    start: usize,
    out_dists: *mut TyrusArray,
    out_prev: *mut TyrusArray,
) {
    let rows = unsafe { std::slice::from_raw_parts(adj_data, adj_length) };
    let adjacency = unsafe { read_weighted_adjacency(rows, tuple_stride) };
    match bellman_ford(&adjacency, start) {
        Ok((dists, prev)) => unsafe {
            fill_i32_array(out_dists, &dists);
            fill_optional_usize_array(out_prev, &prev);
        },
        Err(NegativeCycle) => {
            set_algorithm_error(
                c"ERR_ALGORITHM_NEGATIVE_CYCLE",
                c"negative-weight cycle detected",
            );
            unsafe {
                fill_i32_array(out_dists, &[]);
                fill_optional_usize_array(out_prev, &[]);
            }
        }
    }
}

/// `bellmanFord(g, start) -> [i32[], usize?[]]` over a `Graph` handle.
///
/// # Safety
///
/// `graph` must be a live `TyrusGraph`; both outputs must be writable.
#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_bellman_ford_graph(
    graph: *const TyrusGraph,
    start: usize,
    out_dists: *mut TyrusArray,
    out_prev: *mut TyrusArray,
) {
    let graph = unsafe { graph.as_ref() }.expect("tyrus runtime error: null Graph handle");
    let adjacency = graph_weighted_adjacency(graph);
    match bellman_ford(&adjacency, start) {
        Ok((dists, prev)) => unsafe {
            fill_i32_array(out_dists, &dists);
            fill_optional_usize_array(out_prev, &prev);
        },
        Err(NegativeCycle) => {
            set_algorithm_error(
                c"ERR_ALGORITHM_NEGATIVE_CYCLE",
                c"negative-weight cycle detected",
            );
            unsafe {
                fill_i32_array(out_dists, &[]);
                fill_optional_usize_array(out_prev, &[]);
            }
        }
    }
}

/// `spfa(adj, start) -> [i32[], usize?[]]` over the array form; on a
/// negative-weight cycle sets the pending `AlgorithmError` instead.
///
/// # Safety
///
/// `adj_data` must be `adj_length` readable `TyrusArray` rows whose elements
/// are packed `(usize, i32)` tuple slots of `tuple_stride` bytes; both outputs
/// must be writable.
#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_spfa(
    adj_data: *const TyrusArray,
    adj_length: usize,
    tuple_stride: usize,
    start: usize,
    out_dists: *mut TyrusArray,
    out_prev: *mut TyrusArray,
) {
    let rows = unsafe { std::slice::from_raw_parts(adj_data, adj_length) };
    let adjacency = unsafe { read_weighted_adjacency(rows, tuple_stride) };
    match spfa(&adjacency, start) {
        Ok((dists, prev)) => unsafe {
            fill_i32_array(out_dists, &dists);
            fill_optional_usize_array(out_prev, &prev);
        },
        Err(NegativeCycle) => {
            set_algorithm_error(
                c"ERR_ALGORITHM_NEGATIVE_CYCLE",
                c"negative-weight cycle detected",
            );
            unsafe {
                fill_i32_array(out_dists, &[]);
                fill_optional_usize_array(out_prev, &[]);
            }
        }
    }
}

/// `spfa(g, start) -> [i32[], usize?[]]` over a `Graph` handle.
///
/// # Safety
///
/// `graph` must be a live `TyrusGraph`; both outputs must be writable.
#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_spfa_graph(
    graph: *const TyrusGraph,
    start: usize,
    out_dists: *mut TyrusArray,
    out_prev: *mut TyrusArray,
) {
    let graph = unsafe { graph.as_ref() }.expect("tyrus runtime error: null Graph handle");
    let adjacency = graph_weighted_adjacency(graph);
    match spfa(&adjacency, start) {
        Ok((dists, prev)) => unsafe {
            fill_i32_array(out_dists, &dists);
            fill_optional_usize_array(out_prev, &prev);
        },
        Err(NegativeCycle) => {
            set_algorithm_error(
                c"ERR_ALGORITHM_NEGATIVE_CYCLE",
                c"negative-weight cycle detected",
            );
            unsafe {
                fill_i32_array(out_dists, &[]);
                fill_optional_usize_array(out_prev, &[]);
            }
        }
    }
}

// ─── All-pairs ABI ───

/// `floydWarshall(matrix) -> (i32?)[][]` over the matrix form.
///
/// # Safety
///
/// `matrix_data` must be `matrix_length` readable `TyrusArray` rows whose
/// elements are nullable `i32` pointers; `output` must be writable.
#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_floyd_warshall(
    matrix_data: *const TyrusArray,
    matrix_length: usize,
    output: *mut TyrusArray,
) {
    let rows = unsafe { std::slice::from_raw_parts(matrix_data, matrix_length) };
    let matrix = unsafe { read_weight_matrix(rows) };
    let result = floyd_warshall(&matrix);
    unsafe { fill_optional_matrix(output, &result) };
}

/// `floydWarshall(g) -> (i32?)[][]` over a `Graph` handle.
///
/// # Safety
///
/// `graph` must be a live `TyrusGraph`; `output` must be writable.
#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_floyd_warshall_graph(
    graph: *const TyrusGraph,
    output: *mut TyrusArray,
) {
    let graph = unsafe { graph.as_ref() }.expect("tyrus runtime error: null Graph handle");
    let matrix = graph_weight_matrix(graph);
    let result = floyd_warshall(&matrix);
    unsafe { fill_optional_matrix(output, &result) };
}

/// `johnson(adj) -> (i32?)[][]` over the weighted adjacency form; on a
/// negative-weight cycle sets the pending `AlgorithmError` instead.
///
/// # Safety
///
/// `adj_data` must be `adj_length` readable `TyrusArray` rows whose elements
/// are packed `(usize, i32)` tuple slots of `tuple_stride` bytes; `output`
/// must be writable.
#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_johnson(
    adj_data: *const TyrusArray,
    adj_length: usize,
    tuple_stride: usize,
    output: *mut TyrusArray,
) {
    let rows = unsafe { std::slice::from_raw_parts(adj_data, adj_length) };
    let adjacency = unsafe { read_weighted_adjacency(rows, tuple_stride) };
    match johnson(&adjacency) {
        Ok(result) => unsafe { fill_optional_matrix(output, &result) },
        Err(NegativeCycle) => {
            set_algorithm_error(
                c"ERR_ALGORITHM_NEGATIVE_CYCLE",
                c"negative-weight cycle detected",
            );
            unsafe { fill_optional_matrix(output, &[]) };
        }
    }
}

/// `johnson(g) -> (i32?)[][]` over a `Graph` handle.
///
/// # Safety
///
/// `graph` must be a live `TyrusGraph`; `output` must be writable.
#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_johnson_graph(
    graph: *const TyrusGraph,
    output: *mut TyrusArray,
) {
    let graph = unsafe { graph.as_ref() }.expect("tyrus runtime error: null Graph handle");
    let adjacency = graph_weighted_adjacency(graph);
    match johnson(&adjacency) {
        Ok(result) => unsafe { fill_optional_matrix(output, &result) },
        Err(NegativeCycle) => {
            set_algorithm_error(
                c"ERR_ALGORITHM_NEGATIVE_CYCLE",
                c"negative-weight cycle detected",
            );
            unsafe { fill_optional_matrix(output, &[]) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bfs_visits_in_width_order() {
        let adj = vec![vec![1, 2], vec![0, 3], vec![0], vec![1]];
        assert_eq!(bfs(&adj, 0), vec![0, 1, 2, 3]);
        assert_eq!(bfs(&adj, 3), vec![3, 1, 0, 2]);
    }

    #[test]
    fn dfs_visits_in_depth_order() {
        let adj = vec![vec![1, 2], vec![0, 3], vec![0], vec![1]];
        assert_eq!(dfs(&adj, 0), vec![0, 1, 3, 2]);
    }

    #[test]
    fn iddfs_respects_depth_limit() {
        let adj = vec![vec![1], vec![2], vec![3], vec![]];
        assert_eq!(iddfs(&adj, 0, 0), vec![0]);
        assert_eq!(iddfs(&adj, 0, 1), vec![0, 1]);
        assert_eq!(iddfs(&adj, 0, 2), vec![0, 1, 2]);
        assert_eq!(iddfs(&adj, 0, 3), vec![0, 1, 2, 3]);
    }

    #[test]
    fn dijkstra_finds_shortest_path() {
        let adj = vec![
            vec![(1, 4), (2, 2)],
            vec![(2, 1), (3, 5)],
            vec![(3, 8)],
            vec![],
        ];
        let (path, dist) = dijkstra(&adj, 0, 3).unwrap();
        assert_eq!(path, vec![0, 1, 3]);
        assert_eq!(dist, 9);
        assert!(dijkstra(&adj, 3, 0).is_none());
    }

    #[test]
    fn a_star_matches_dijkstra_with_zero_heuristic() {
        let adj = vec![
            vec![(1, 4), (2, 2)],
            vec![(2, 1), (3, 5)],
            vec![(3, 8)],
            vec![],
        ];
        let h = vec![0, 0, 0, 0];
        let (path, dist) = a_star(&adj, 0, 3, &h).unwrap();
        assert_eq!(path, vec![0, 1, 3]);
        assert_eq!(dist, 9);
    }

    #[test]
    fn bellman_ford_supports_negative_weights() {
        let adj = vec![vec![(1, 1)], vec![(2, -3)], vec![(0, 2)]];
        let (dists, prev) = bellman_ford(&adj, 0).unwrap();
        assert_eq!(dists, vec![0, 1, -2]);
        assert_eq!(prev, vec![None, Some(0), Some(1)]);
    }

    #[test]
    fn bellman_ford_detects_negative_cycle() {
        let adj = vec![vec![(1, 1)], vec![(2, -3)], vec![(0, -1)]];
        assert!(bellman_ford(&adj, 0).is_err());
    }

    #[test]
    fn spfa_matches_bellman_ford() {
        let adj = vec![vec![(1, 1)], vec![(2, -3)], vec![(0, 2)]];
        assert_eq!(spfa(&adj, 0).unwrap().0, vec![0, 1, -2]);
        let cycle = vec![vec![(1, 1)], vec![(2, -3)], vec![(0, -1)]];
        assert!(spfa(&cycle, 0).is_err());
    }

    #[test]
    fn floyd_warshall_all_pairs() {
        let matrix = vec![
            vec![Some(0), Some(5), None],
            vec![None, Some(0), Some(2)],
            vec![Some(3), None, Some(0)],
        ];
        let result = floyd_warshall(&matrix);
        assert_eq!(result[0][2], Some(7));
        assert_eq!(result[2][1], Some(8));
        assert_eq!(result[0][0], Some(0));
    }

    #[test]
    fn johnson_matches_floyd_warshall() {
        let adj = vec![vec![(1, 5), (2, 8)], vec![(2, 2)], vec![(0, 3)]];
        let result = johnson(&adj).unwrap();
        assert_eq!(result[0][2], Some(7));
        assert_eq!(result[2][1], Some(8));
        assert_eq!(result[1][0], Some(5));
    }

    #[test]
    fn johnson_detects_negative_cycle() {
        let adj = vec![vec![(1, 1)], vec![(2, -3)], vec![(0, -1)]];
        assert!(johnson(&adj).is_err());
    }
}
