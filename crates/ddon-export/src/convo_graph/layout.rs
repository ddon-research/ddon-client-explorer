//! Deterministic layered graph layout with centered columns.
//!
//! Assigns each node an integer layer via cycle-safe longest-path topological layering and places
//! nodes within each layer along horizontally centered columns so interactive viewers never suffer
//! from force-simulation jitter.

use std::collections::BTreeSet;

/// Horizontal spacing between adjacent nodes within the same layer.
const HORIZONTAL_SPACING: f32 = 220.0;
/// Vertical spacing between successive layers.
const VERTICAL_SPACING: f32 = 140.0;

/// Computed layout coordinates and layer index for one graph node.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NodePlacement {
    /// Zero-based topological/BFS layer index.
    pub(crate) layer: usize,
    /// Horizontal coordinate centered around `0.0` within the layer.
    pub(crate) x: f32,
    /// Vertical coordinate increasing by layer (`layer * VERTICAL_SPACING`).
    pub(crate) y: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum VisitState {
    Unvisited,
    Active,
    Done,
}

/// Assigns deterministic `(layer, x, y)` coordinates for `node_count` nodes connected by
/// directed `edges` `(from_index, to_index)`.
///
/// Self-loops and out-of-range indices are ignored for layering, cycles are broken deterministically
/// via iterative DFS back-edge detection, and nodes within each layer are ordered by predecessor
/// barycenter with node index tie-breaking.
pub(crate) fn assign_layered_coordinates(
    node_count: usize,
    edges: &[(usize, usize)],
) -> Vec<NodePlacement> {
    if node_count == 0 {
        return Vec::new();
    }
    let adjacency = build_adjacency(node_count, edges);
    let dag_edges = break_cycles(node_count, &adjacency);
    let layers = compute_longest_layers(node_count, &dag_edges);
    place_centered_columns(node_count, &layers, &dag_edges)
}

fn build_adjacency(node_count: usize, edges: &[(usize, usize)]) -> Vec<Vec<usize>> {
    let mut adj = vec![Vec::new(); node_count];
    for &(from, to) in edges {
        if from < node_count && to < node_count && from != to {
            adj[from].push(to);
        }
    }
    for list in &mut adj {
        list.sort_unstable();
        list.dedup();
    }
    adj
}

fn break_cycles(node_count: usize, adjacency: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut in_degree = vec![0usize; node_count];
    for targets in adjacency {
        for &to in targets {
            in_degree[to] += 1;
        }
    }
    let mut roots: Vec<usize> = (0..node_count).filter(|&i| in_degree[i] == 0).collect();
    for (i, &deg) in in_degree.iter().enumerate() {
        if deg > 0 {
            roots.push(i);
        }
    }

    let mut state = vec![VisitState::Unvisited; node_count];
    let mut dag = vec![Vec::new(); node_count];

    for start in roots {
        if state[start] != VisitState::Unvisited {
            continue;
        }
        dfs_acyclic(start, adjacency, &mut state, &mut dag);
    }
    dag
}

fn dfs_acyclic(
    start: usize,
    adjacency: &[Vec<usize>],
    state: &mut [VisitState],
    dag: &mut [Vec<usize>],
) {
    let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
    state[start] = VisitState::Active;
    while let Some((node, next_idx)) = stack.last_mut() {
        let cur = *node;
        let idx = *next_idx;
        if idx >= adjacency[cur].len() {
            state[cur] = VisitState::Done;
            stack.pop();
            continue;
        }
        *next_idx += 1;
        let target = adjacency[cur][idx];
        match state[target] {
            VisitState::Active => {
                // Back-edge forms a cycle; omit from the DAG used for layering.
            }
            VisitState::Done => {
                dag[cur].push(target);
            }
            VisitState::Unvisited => {
                dag[cur].push(target);
                state[target] = VisitState::Active;
                stack.push((target, 0));
            }
        }
    }
}

fn compute_longest_layers(node_count: usize, dag: &[Vec<usize>]) -> Vec<usize> {
    let mut in_degree = vec![0usize; node_count];
    for targets in dag {
        for &to in targets {
            in_degree[to] += 1;
        }
    }
    let mut ready = BTreeSet::new();
    for (idx, &deg) in in_degree.iter().enumerate() {
        if deg == 0 {
            ready.insert(idx);
        }
    }
    let mut layers = vec![0usize; node_count];
    while let Some(node) = ready.pop_first() {
        let next_layer = layers[node].saturating_add(1);
        for &to in &dag[node] {
            if next_layer > layers[to] {
                layers[to] = next_layer;
            }
            in_degree[to] = in_degree[to].saturating_sub(1);
            if in_degree[to] == 0 {
                ready.insert(to);
            }
        }
    }
    layers
}

fn place_centered_columns(
    node_count: usize,
    layers: &[usize],
    dag: &[Vec<usize>],
) -> Vec<NodePlacement> {
    let max_layer = layers.iter().copied().max().unwrap_or(0);
    let mut by_layer: Vec<Vec<usize>> = vec![Vec::new(); max_layer + 1];
    for (node, &layer) in layers.iter().enumerate() {
        by_layer[layer].push(node);
    }

    let mut preds: Vec<Vec<usize>> = vec![Vec::new(); node_count];
    for (from, targets) in dag.iter().enumerate() {
        for &to in targets {
            preds[to].push(from);
        }
    }

    let mut col_of = vec![0usize; node_count];
    for (layer_idx, nodes) in by_layer.iter_mut().enumerate() {
        if layer_idx > 0 {
            nodes.sort_by(|&a, &b| {
                let ba = barycenter(&preds[a], &col_of);
                let bb = barycenter(&preds[b], &col_of);
                ba.total_cmp(&bb).then_with(|| a.cmp(&b))
            });
        }
        for (col, &node) in nodes.iter().enumerate() {
            col_of[node] = col;
        }
    }

    let mut placements = vec![
        NodePlacement {
            layer: 0,
            x: 0.0,
            y: 0.0,
        };
        node_count
    ];
    for (layer_idx, nodes) in by_layer.iter().enumerate() {
        let count = nodes.len();
        #[expect(
            clippy::cast_precision_loss,
            reason = "graph layer widths and depths fit comfortably within f32"
        )]
        let half_span = (count.saturating_sub(1) as f32) * 0.5;
        #[expect(
            clippy::cast_precision_loss,
            reason = "graph layer depth fits comfortably within f32"
        )]
        let y = (layer_idx as f32) * VERTICAL_SPACING;
        for (col, &node) in nodes.iter().enumerate() {
            #[expect(
                clippy::cast_precision_loss,
                reason = "column index fits comfortably within f32"
            )]
            let x = ((col as f32) - half_span) * HORIZONTAL_SPACING;
            placements[node] = NodePlacement {
                layer: layer_idx,
                x,
                y,
            };
        }
    }
    placements
}

fn barycenter(preds: &[usize], col_of: &[usize]) -> f32 {
    if preds.is_empty() {
        return f32::MAX;
    }
    let sum: usize = preds.iter().map(|&p| col_of[p]).sum();
    #[expect(
        clippy::cast_precision_loss,
        reason = "predecessor count and column sum fit comfortably within f32"
    )]
    {
        (sum as f32) / (preds.len() as f32)
    }
}
