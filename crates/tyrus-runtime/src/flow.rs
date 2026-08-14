//! Maximum-flow, minimum-cut, and minimum-cost-flow algorithms.

use std::collections::VecDeque;
use std::ffi::c_void;
use std::ptr;

use crate::{tyrus_panic, TyrusArray};

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
}

fn invalid_vertex() -> ! {
    unsafe { tyrus_panic(c"tyrus runtime error: flow vertex is out of bounds".as_ptr()) }
}

unsafe fn read_matrix(rows: *const TyrusArray, length: usize) -> Vec<Vec<i32>> {
    let rows = unsafe { std::slice::from_raw_parts(rows, length) };
    rows.iter()
        .map(|row| {
            (0..row.length)
                .map(|index| unsafe { ptr::read_unaligned(row.data.cast::<i32>().add(index)) })
                .collect()
        })
        .collect()
}

fn validate(capacity: &[Vec<i32>], source: usize, sink: usize) {
    if source >= capacity.len()
        || sink >= capacity.len()
        || capacity.iter().any(|row| row.len() != capacity.len())
    {
        invalid_vertex();
    }
}

fn max_flow_edmonds_karp(
    capacity: &[Vec<i32>],
    source: usize,
    sink: usize,
) -> (i32, Vec<Vec<i32>>) {
    validate(capacity, source, sink);
    let n = capacity.len();
    let mut residual = capacity.to_vec();
    let mut flow = vec![vec![0; n]; n];
    let mut total: i32 = 0;
    if source == sink {
        return (0, flow);
    }
    loop {
        let mut parent = vec![None; n];
        let mut queue = VecDeque::new();
        parent[source] = Some(source);
        queue.push_back(source);
        while let Some(u) = queue.pop_front() {
            for v in 0..n {
                if parent[v].is_none() && residual[u][v] > 0 {
                    parent[v] = Some(u);
                    queue.push_back(v);
                }
            }
        }
        if parent[sink].is_none() {
            break;
        }
        let mut pushed = i32::MAX;
        let mut v = sink;
        while v != source {
            let u = parent[v].unwrap();
            pushed = pushed.min(residual[u][v]);
            v = u;
        }
        v = sink;
        while v != source {
            let u = parent[v].unwrap();
            residual[u][v] -= pushed;
            residual[v][u] = residual[v][u].saturating_add(pushed);
            flow[u][v] = flow[u][v].saturating_add(pushed);
            flow[v][u] = flow[v][u].saturating_sub(pushed);
            v = u;
        }
        total = total.saturating_add(pushed);
    }
    (total, flow)
}

fn max_flow_dinic(capacity: &[Vec<i32>], source: usize, sink: usize) -> (i32, Vec<Vec<i32>>) {
    validate(capacity, source, sink);
    let n = capacity.len();
    let mut residual = capacity.to_vec();
    let mut flow = vec![vec![0; n]; n];
    let mut total: i32 = 0;
    if source == sink {
        return (0, flow);
    }
    loop {
        let mut level = vec![-1; n];
        let mut queue = VecDeque::new();
        level[source] = 0;
        queue.push_back(source);
        while let Some(u) = queue.pop_front() {
            for v in 0..n {
                if level[v] < 0 && residual[u][v] > 0 {
                    level[v] = level[u] + 1;
                    queue.push_back(v);
                }
            }
        }
        if level[sink] < 0 {
            break;
        }
        let mut next = vec![0; n];
        loop {
            let pushed = dinic_dfs(
                source,
                sink,
                i32::MAX,
                &mut residual,
                &mut flow,
                &level,
                &mut next,
            );
            if pushed == 0 {
                break;
            }
            total = total.saturating_add(pushed);
        }
    }
    (total, flow)
}

fn dinic_dfs(
    u: usize,
    sink: usize,
    limit: i32,
    residual: &mut [Vec<i32>],
    flow: &mut [Vec<i32>],
    level: &[i32],
    next: &mut [usize],
) -> i32 {
    if u == sink {
        return limit;
    }
    while next[u] < residual.len() {
        let v = next[u];
        if level[v] == level[u] + 1 && residual[u][v] > 0 {
            let pushed = dinic_dfs(
                v,
                sink,
                limit.min(residual[u][v]),
                residual,
                flow,
                level,
                next,
            );
            if pushed > 0 {
                residual[u][v] -= pushed;
                residual[v][u] = residual[v][u].saturating_add(pushed);
                flow[u][v] = flow[u][v].saturating_add(pushed);
                flow[v][u] = flow[v][u].saturating_sub(pushed);
                return pushed;
            }
        }
        next[u] += 1;
    }
    0
}

fn max_flow_push_relabel(
    capacity: &[Vec<i32>],
    source: usize,
    sink: usize,
) -> (i32, Vec<Vec<i32>>) {
    validate(capacity, source, sink);
    let n = capacity.len();
    let mut residual = capacity.to_vec();
    let mut flow = vec![vec![0; n]; n];
    let mut excess = vec![0i32; n];
    let mut height = vec![0usize; n];
    if source == sink {
        return (0, flow);
    }
    height[source] = n;
    for v in 0..n {
        let amount = residual[source][v];
        if amount > 0 {
            residual[source][v] -= amount;
            residual[v][source] = residual[v][source].saturating_add(amount);
            flow[source][v] += amount;
            flow[v][source] -= amount;
            excess[v] += amount;
        }
    }
    let mut active: VecDeque<usize> = (0..n)
        .filter(|&v| v != source && v != sink && excess[v] > 0)
        .collect();
    while let Some(u) = active.pop_front() {
        while excess[u] > 0 {
            let mut pushed = false;
            for v in 0..n {
                if residual[u][v] > 0 && height[u] == height[v] + 1 {
                    let amount = excess[u].min(residual[u][v]);
                    residual[u][v] -= amount;
                    residual[v][u] = residual[v][u].saturating_add(amount);
                    flow[u][v] += amount;
                    flow[v][u] -= amount;
                    excess[u] -= amount;
                    excess[v] += amount;
                    if v != source && v != sink && excess[v] == amount {
                        active.push_back(v);
                    }
                    pushed = true;
                    if excess[u] == 0 {
                        break;
                    }
                }
            }
            if !pushed {
                height[u] = height[u].saturating_add(1);
            }
        }
    }
    (excess[sink], flow)
}

fn flow_edges(flow: &[Vec<i32>]) -> Vec<(usize, usize, i32)> {
    flow.iter()
        .enumerate()
        .flat_map(|(u, row)| {
            row.iter()
                .enumerate()
                .filter_map(move |(v, &value)| (value > 0).then_some((u, v, value)))
        })
        .collect()
}

fn min_cut(capacity: &[Vec<i32>], source: usize, sink: usize) -> (i32, Vec<(usize, usize)>) {
    let (value, flow) = max_flow_dinic(capacity, source, sink);
    let n = capacity.len();
    let mut seen = vec![false; n];
    let mut queue = VecDeque::new();
    seen[source] = true;
    queue.push_back(source);
    while let Some(u) = queue.pop_front() {
        for v in 0..n {
            if !seen[v] && capacity[u][v] - flow[u][v] > 0 {
                seen[v] = true;
                queue.push_back(v);
            }
        }
    }
    let mut cut = Vec::new();
    for u in 0..n {
        for v in 0..n {
            if seen[u] && !seen[v] && capacity[u][v] > 0 {
                cut.push((u, v));
            }
        }
    }
    (value, cut)
}

fn min_cost_max_flow(
    edges: &[(usize, usize, i32, i32)],
    vertices: usize,
    source: usize,
    sink: usize,
) -> (i32, i32) {
    if source >= vertices || sink >= vertices {
        invalid_vertex();
    }
    #[derive(Clone, Copy)]
    struct ResidualEdge {
        to: usize,
        rev: usize,
        cap: i32,
        cost: i32,
    }
    let mut graph = vec![Vec::<ResidualEdge>::new(); vertices];
    for &(u, v, cap, weight) in edges {
        if u >= vertices || v >= vertices {
            invalid_vertex();
        }
        let forward_index = graph[u].len();
        let reverse_index = graph[v].len();
        graph[u].push(ResidualEdge {
            to: v,
            rev: reverse_index,
            cap,
            cost: weight,
        });
        graph[v].push(ResidualEdge {
            to: u,
            rev: forward_index,
            cap: 0,
            cost: -weight,
        });
    }
    let mut total_flow: i32 = 0;
    let mut total_cost: i32 = 0;
    loop {
        let mut dist = vec![i32::MAX; vertices];
        let mut parent = vec![None; vertices];
        let mut queue = VecDeque::new();
        let mut active = vec![false; vertices];
        dist[source] = 0;
        queue.push_back(source);
        active[source] = true;
        while let Some(u) = queue.pop_front() {
            active[u] = false;
            for (index, edge) in graph[u].iter().enumerate() {
                if edge.cap > 0
                    && dist[u] != i32::MAX
                    && dist[u].saturating_add(edge.cost) < dist[edge.to]
                {
                    dist[edge.to] = dist[u].saturating_add(edge.cost);
                    parent[edge.to] = Some((u, index));
                    if !active[edge.to] {
                        active[edge.to] = true;
                        queue.push_back(edge.to);
                    }
                }
            }
        }
        if parent[sink].is_none() {
            break;
        }
        let mut pushed = i32::MAX;
        let mut v = sink;
        while v != source {
            let (u, index) = parent[v].unwrap();
            pushed = pushed.min(graph[u][index].cap);
            v = u;
        }
        v = sink;
        while v != source {
            let (u, index) = parent[v].unwrap();
            let reverse = graph[u][index].rev;
            let to = graph[u][index].to;
            graph[u][index].cap -= pushed;
            graph[to][reverse].cap = graph[to][reverse].cap.saturating_add(pushed);
            v = u;
        }
        total_flow = total_flow.saturating_add(pushed);
        total_cost = total_cost.saturating_add(pushed.saturating_mul(dist[sink]));
    }
    (total_flow, total_cost)
}

unsafe fn fill_triples(output: *mut TyrusArray, values: &[(usize, usize, i32)]) {
    let stride = 24;
    let data = if values.is_empty() {
        ptr::null_mut()
    } else {
        unsafe { malloc(values.len() * stride).cast::<u8>() }
    };
    if values.len() > 0 && data.is_null() {
        unsafe { tyrus_panic(c"tyrus runtime error: flow result allocation failed".as_ptr()) }
    }
    for (i, &(u, v, w)) in values.iter().enumerate() {
        let slot = unsafe { data.add(i * stride) };
        unsafe {
            ptr::write_unaligned(slot.cast::<usize>(), u);
            ptr::write_unaligned(slot.add(8).cast::<usize>(), v);
            ptr::write_unaligned(slot.add(16).cast::<i32>(), w);
        }
    }
    unsafe {
        *output = TyrusArray {
            data: data.cast(),
            length: values.len(),
            capacity: values.len(),
        };
    }
}
unsafe fn fill_pairs(output: *mut TyrusArray, values: &[(usize, usize)]) {
    let stride = 16;
    let data = if values.is_empty() {
        ptr::null_mut()
    } else {
        unsafe { malloc(values.len() * stride).cast::<u8>() }
    };
    if values.len() > 0 && data.is_null() {
        unsafe { tyrus_panic(c"tyrus runtime error: cut result allocation failed".as_ptr()) }
    }
    for (i, &(u, v)) in values.iter().enumerate() {
        let slot = unsafe { data.add(i * stride) };
        unsafe {
            ptr::write_unaligned(slot.cast::<usize>(), u);
            ptr::write_unaligned(slot.add(8).cast::<usize>(), v);
        }
    }
    unsafe {
        *output = TyrusArray {
            data: data.cast(),
            length: values.len(),
            capacity: values.len(),
        };
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_edmonds_karp(
    rows: *const TyrusArray,
    length: usize,
    source: usize,
    sink: usize,
    out_value: *mut i32,
    out_edges: *mut TyrusArray,
) {
    let capacity = unsafe { read_matrix(rows, length) };
    let (value, flow) = max_flow_edmonds_karp(&capacity, source, sink);
    unsafe {
        *out_value = value;
        fill_triples(out_edges, &flow_edges(&flow));
    }
}
#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_dinic(
    rows: *const TyrusArray,
    length: usize,
    source: usize,
    sink: usize,
    out_value: *mut i32,
    out_edges: *mut TyrusArray,
) {
    let capacity = unsafe { read_matrix(rows, length) };
    let (value, flow) = max_flow_dinic(&capacity, source, sink);
    unsafe {
        *out_value = value;
        fill_triples(out_edges, &flow_edges(&flow));
    }
}
#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_push_relabel(
    rows: *const TyrusArray,
    length: usize,
    source: usize,
    sink: usize,
    out_value: *mut i32,
    out_edges: *mut TyrusArray,
) {
    let capacity = unsafe { read_matrix(rows, length) };
    let (value, flow) = max_flow_push_relabel(&capacity, source, sink);
    unsafe {
        *out_value = value;
        fill_triples(out_edges, &flow_edges(&flow));
    }
}
#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_min_cut(
    rows: *const TyrusArray,
    length: usize,
    source: usize,
    sink: usize,
    out_value: *mut i32,
    out_edges: *mut TyrusArray,
) {
    let capacity = unsafe { read_matrix(rows, length) };
    let (value, cut) = min_cut(&capacity, source, sink);
    unsafe {
        *out_value = value;
        fill_pairs(out_edges, &cut);
    }
}
#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_min_cost_max_flow(
    data: *const u8,
    length: usize,
    stride: usize,
    vertices: usize,
    source: usize,
    sink: usize,
    out_flow: *mut i32,
    out_cost: *mut i32,
) {
    let mut edges = Vec::with_capacity(length);
    for index in 0..length {
        let slot = unsafe { data.add(index * stride) };
        edges.push((
            unsafe { ptr::read_unaligned(slot.cast::<usize>()) },
            unsafe { ptr::read_unaligned(slot.add(8).cast::<usize>()) },
            unsafe { ptr::read_unaligned(slot.add(16).cast::<i32>()) },
            unsafe { ptr::read_unaligned(slot.add(20).cast::<i32>()) },
        ));
    }
    let (flow, cost) = min_cost_max_flow(&edges, vertices, source, sink);
    unsafe {
        *out_flow = flow;
        *out_cost = cost;
    }
}
