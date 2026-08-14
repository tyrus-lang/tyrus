//! Minimum-spanning-tree algorithms exposed by `tyrus:algorithm`.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::ffi::c_void;
use std::ptr;

use crate::{tyrus_panic, TyrusArray};

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Edge {
    u: usize,
    v: usize,
    w: i32,
}

struct DisjointSet {
    parent: Vec<usize>,
    rank: Vec<usize>,
}

impl DisjointSet {
    fn new(size: usize) -> Self {
        Self {
            parent: (0..size).collect(),
            rank: vec![0; size],
        }
    }

    fn find(&mut self, value: usize) -> usize {
        if self.parent[value] != value {
            self.parent[value] = self.find(self.parent[value]);
        }
        self.parent[value]
    }

    fn union(&mut self, left: usize, right: usize) -> bool {
        let mut left = self.find(left);
        let mut right = self.find(right);
        if left == right {
            return false;
        }
        if self.rank[left] < self.rank[right] {
            std::mem::swap(&mut left, &mut right);
        }
        self.parent[right] = left;
        if self.rank[left] == self.rank[right] {
            self.rank[left] += 1;
        }
        true
    }
}

fn invalid_vertex() -> ! {
    unsafe { tyrus_panic(c"tyrus runtime error: MST vertex is out of bounds".as_ptr()) }
}

unsafe fn read_edges(data: *const u8, length: usize, stride: usize) -> Vec<Edge> {
    let mut edges = Vec::with_capacity(length);
    for index in 0..length {
        let slot = unsafe { data.add(index * stride) };
        let u = unsafe { ptr::read_unaligned(slot.cast::<usize>()) };
        let v = unsafe { ptr::read_unaligned(slot.add(8).cast::<usize>()) };
        let w = unsafe { ptr::read_unaligned(slot.add(16).cast::<i32>()) };
        edges.push(Edge { u, v, w });
    }
    edges
}

unsafe fn read_adjacency(
    rows: *const TyrusArray,
    length: usize,
    stride: usize,
) -> Vec<Vec<(usize, i32)>> {
    let rows = unsafe { std::slice::from_raw_parts(rows, length) };
    rows.iter()
        .map(|row| {
            (0..row.length)
                .map(|index| {
                    let slot = unsafe { row.data.cast::<u8>().add(index * stride) };
                    let vertex = unsafe { ptr::read_unaligned(slot.cast::<usize>()) };
                    let weight = unsafe { ptr::read_unaligned(slot.add(8).cast::<i32>()) };
                    (vertex, weight)
                })
                .collect()
        })
        .collect()
}

fn kruskal_impl(mut edges: Vec<Edge>, vertices: usize) -> Vec<Edge> {
    let mut set = DisjointSet::new(vertices);
    edges.sort_by_key(|edge| edge.w);
    edges
        .into_iter()
        .filter(|edge| {
            if edge.u >= vertices || edge.v >= vertices {
                invalid_vertex();
            }
            set.union(edge.u, edge.v)
        })
        .take(vertices.saturating_sub(1))
        .collect()
}

fn prim_impl(adjacency: &[Vec<(usize, i32)>], origin: usize) -> Vec<Edge> {
    if origin >= adjacency.len() {
        invalid_vertex();
    }
    let mut visited = vec![false; adjacency.len()];
    let mut heap = BinaryHeap::new();
    let mut result = Vec::new();
    visited[origin] = true;
    for &(vertex, weight) in &adjacency[origin] {
        heap.push(Reverse((weight, origin, vertex)));
    }
    while let Some(Reverse((weight, from, to))) = heap.pop() {
        if to >= adjacency.len() {
            invalid_vertex();
        }
        if visited[to] {
            continue;
        }
        visited[to] = true;
        result.push(Edge {
            u: from,
            v: to,
            w: weight,
        });
        for &(next, next_weight) in &adjacency[to] {
            if next >= adjacency.len() {
                invalid_vertex();
            }
            if !visited[next] {
                heap.push(Reverse((next_weight, to, next)));
            }
        }
    }
    result
}

fn boruvka_impl(edges: &[Edge], vertices: usize) -> Vec<Edge> {
    let mut set = DisjointSet::new(vertices);
    let mut result = Vec::new();
    while result.len() < vertices.saturating_sub(1) {
        let mut cheapest = vec![None; vertices];
        for &edge in edges {
            if edge.u >= vertices || edge.v >= vertices {
                invalid_vertex();
            }
            let left = set.find(edge.u);
            let right = set.find(edge.v);
            if left == right {
                continue;
            }
            if cheapest[left].is_none_or(|current: Edge| edge.w < current.w) {
                cheapest[left] = Some(edge);
            }
            if cheapest[right].is_none_or(|current: Edge| edge.w < current.w) {
                cheapest[right] = Some(edge);
            }
        }
        let mut merged = false;
        for edge in cheapest.into_iter().flatten() {
            if set.union(edge.u, edge.v) {
                result.push(edge);
                merged = true;
            }
        }
        if !merged {
            break;
        }
    }
    result
}

#[derive(Clone, Copy)]
enum SteinerChoice {
    None,
    Base,
    Merge(usize),
    Relax(usize, usize),
}

fn steiner_impl(edges: &[Edge], vertices: usize, terminals: &[usize]) -> Vec<Edge> {
    if terminals.is_empty() {
        return Vec::new();
    }
    if terminals.iter().any(|&terminal| terminal >= vertices) {
        invalid_vertex();
    }
    if terminals.len() >= usize::BITS as usize || terminals.len() > 20 {
        return Vec::new();
    }
    let mut adjacency = vec![Vec::<(usize, i32, usize)>::new(); vertices];
    for (edge_id, &edge) in edges.iter().enumerate() {
        if edge.u >= vertices || edge.v >= vertices {
            invalid_vertex();
        }
        adjacency[edge.u].push((edge.v, edge.w, edge_id));
        adjacency[edge.v].push((edge.u, edge.w, edge_id));
    }
    let masks = 1usize << terminals.len();
    let mut dp = vec![vec![i32::MAX; vertices]; masks];
    let mut choices = vec![vec![SteinerChoice::None; vertices]; masks];
    for (index, &terminal) in terminals.iter().enumerate() {
        dp[1usize << index][terminal] = 0;
        choices[1usize << index][terminal] = SteinerChoice::Base;
    }
    for mask in 1..masks {
        if mask.count_ones() > 1 {
            let mut sub = (mask - 1) & mask;
            while sub > 0 {
                let other = mask ^ sub;
                if other > 0 && sub < other {
                    for vertex in 0..vertices {
                        let cost = dp[sub][vertex].saturating_add(dp[other][vertex]);
                        if cost < dp[mask][vertex] {
                            dp[mask][vertex] = cost;
                            choices[mask][vertex] = SteinerChoice::Merge(sub);
                        }
                    }
                }
                sub = (sub - 1) & mask;
            }
        }
        let mut heap = BinaryHeap::new();
        for vertex in 0..vertices {
            if dp[mask][vertex] != i32::MAX {
                heap.push(Reverse((dp[mask][vertex], vertex)));
            }
        }
        while let Some(Reverse((cost, vertex))) = heap.pop() {
            if cost != dp[mask][vertex] {
                continue;
            }
            for &(next, weight, edge_id) in &adjacency[vertex] {
                let next_cost = cost.saturating_add(weight);
                if next_cost < dp[mask][next] {
                    dp[mask][next] = next_cost;
                    choices[mask][next] = SteinerChoice::Relax(vertex, edge_id);
                    heap.push(Reverse((next_cost, next)));
                }
            }
        }
    }
    let full = masks - 1;
    let Some((root, _)) = dp[full]
        .iter()
        .enumerate()
        .filter(|(_, cost)| **cost != i32::MAX)
        .min_by_key(|(_, cost)| **cost)
    else {
        return Vec::new();
    };
    fn reconstruct(
        mask: usize,
        vertex: usize,
        choices: &[Vec<SteinerChoice>],
        used: &mut Vec<usize>,
    ) {
        match choices[mask][vertex] {
            SteinerChoice::None | SteinerChoice::Base => {}
            SteinerChoice::Merge(sub) => {
                reconstruct(sub, vertex, choices, used);
                reconstruct(mask ^ sub, vertex, choices, used);
            }
            SteinerChoice::Relax(previous, edge_id) => {
                reconstruct(mask, previous, choices, used);
                used.push(edge_id);
            }
        }
    }
    let mut used = Vec::new();
    reconstruct(full, root, &choices, &mut used);
    used.sort_unstable();
    used.dedup();
    used.into_iter().map(|edge_id| edges[edge_id]).collect()
}

unsafe fn fill_edges(output: *mut TyrusArray, edges: &[Edge]) {
    let stride = 24usize;
    let bytes = edges.len().checked_mul(stride).unwrap_or_else(|| unsafe {
        tyrus_panic(c"tyrus runtime error: MST result is too large".as_ptr())
    });
    let data = if bytes == 0 {
        ptr::null_mut()
    } else {
        unsafe { malloc(bytes).cast::<u8>() }
    };
    if bytes != 0 && data.is_null() {
        unsafe { tyrus_panic(c"tyrus runtime error: MST result allocation failed".as_ptr()) }
    }
    for (index, edge) in edges.iter().enumerate() {
        let slot = unsafe { data.add(index * stride) };
        unsafe {
            ptr::write_unaligned(slot.cast::<usize>(), edge.u);
            ptr::write_unaligned(slot.add(8).cast::<usize>(), edge.v);
            ptr::write_unaligned(slot.add(16).cast::<i32>(), edge.w);
        }
    }
    unsafe {
        *output = TyrusArray {
            data: data.cast(),
            length: edges.len(),
            capacity: edges.len(),
        };
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_kruskal(
    data: *const u8,
    length: usize,
    stride: usize,
    vertices: usize,
    output: *mut TyrusArray,
) {
    let edges = unsafe { read_edges(data, length, stride) };
    let result = kruskal_impl(edges, vertices);
    unsafe { fill_edges(output, &result) };
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_prim(
    rows: *const TyrusArray,
    length: usize,
    stride: usize,
    origin: usize,
    output: *mut TyrusArray,
) {
    let adjacency = unsafe { read_adjacency(rows, length, stride) };
    let result = prim_impl(&adjacency, origin);
    unsafe { fill_edges(output, &result) };
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_boruvka(
    data: *const u8,
    length: usize,
    stride: usize,
    vertices: usize,
    output: *mut TyrusArray,
) {
    let edges = unsafe { read_edges(data, length, stride) };
    let result = boruvka_impl(&edges, vertices);
    unsafe { fill_edges(output, &result) };
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_steiner_tree(
    data: *const u8,
    length: usize,
    stride: usize,
    vertices: usize,
    terminals: *const usize,
    terminal_count: usize,
    output: *mut TyrusArray,
) {
    let edges = unsafe { read_edges(data, length, stride) };
    let terminals = unsafe { std::slice::from_raw_parts(terminals, terminal_count) };
    let result = steiner_impl(&edges, vertices, terminals);
    unsafe { fill_edges(output, &result) };
}
