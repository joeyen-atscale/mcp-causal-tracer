// mcp-causal-tracer — traverse the concept graph to explain metric deltas.
//
// Provides structural derivation-path reasoning, NOT statistical causal
// inference. Every result is labeled evidence_type: "structural".

use std::collections::{HashMap, HashSet, VecDeque};

use mcp_concept_graph::{ConceptGraph, EdgeKind};
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// DatasetSummary (standalone, mirrors dh-spec shape via serde_json::Value)
// ---------------------------------------------------------------------------

/// Lightweight in-crate representation of a DatasetSummary from dh-spec.
/// We parse only the fields we need; everything else is ignored.
#[derive(Debug, Clone, Deserialize)]
pub struct DatasetSummary {
    pub handle_id: String,
    pub row_count: Option<u64>,
    #[serde(default)]
    pub columns: Vec<ColumnMeta>,
    /// stat key = measure unique_name or label (display name)
    #[serde(default)]
    pub stats: HashMap<String, ColumnStats>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ColumnMeta {
    pub name: String,
    pub unique_name: String,
    pub dtype: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ColumnStats {
    pub mean: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub sum: Option<f64>,
    pub distinct: Option<u64>,
}

// ---------------------------------------------------------------------------
// Output types
// ---------------------------------------------------------------------------

const EVIDENCE_TYPE: &str = "structural";
const ANALYSIS_NOTE: &str =
    "Results show structural derivation paths. Statistical causation requires additional analysis.";

#[derive(Debug, Clone, Serialize)]
pub struct TracerOutput {
    pub target: String,
    pub delta_fraction: Option<f64>,
    pub evidence_type: &'static str,
    pub analysis_note: &'static str,
    pub causal_paths: Vec<CausalPath>,
}

impl TracerOutput {
    pub fn new(target: String, delta_fraction: Option<f64>, causal_paths: Vec<CausalPath>) -> Self {
        TracerOutput {
            target,
            delta_fraction,
            evidence_type: EVIDENCE_TYPE,
            analysis_note: ANALYSIS_NOTE,
            causal_paths,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CausalPath {
    pub rank: usize,
    pub path: Vec<String>,
    pub path_edge_kinds: Vec<String>,
    pub corroboration: Corroboration,
    pub intermediate_deltas: HashMap<String, f64>,
    pub confidence: Confidence,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Corroboration {
    Corroborated,
    StructuralOnly,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    High,
    Medium,
    Low,
}

// ---------------------------------------------------------------------------
// Error type
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub enum TracerError {
    TargetNotFound,
}

impl std::fmt::Display for TracerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TracerError::TargetNotFound => write!(f, "target not found in concept graph"),
        }
    }
}

// ---------------------------------------------------------------------------
// Core tracer
// ---------------------------------------------------------------------------

pub struct TracerConfig {
    pub target: String,
    pub max_depth: usize,
    pub top_k: usize,
}

/// Look up a stat mean for a node by trying its label first, then its id.
fn node_mean<'a>(
    summary: &'a DatasetSummary,
    node_id: &str,
    node_label: &str,
) -> Option<f64> {
    summary
        .stats
        .get(node_label)
        .or_else(|| summary.stats.get(node_id))
        .and_then(|s| s.mean)
}

/// Compute (mean_b - mean_a) / |mean_a|; returns None if mean_a is 0 or missing.
fn compute_delta(mean_a: f64, mean_b: f64) -> Option<f64> {
    if mean_a == 0.0 {
        None
    } else {
        Some((mean_b - mean_a) / mean_a.abs())
    }
}

/// Determine which edges to follow from `node_id` when looking for dependencies
/// (what does this node depend on).
///
/// Rules from PRD:
/// - Follow inbound DerivesFrom edges (the node is the `to` end → find `from` nodes)
/// - Follow outbound AggregatesVia edges
/// - Follow outbound FiltersBy edges
fn dependency_edges<'g>(
    graph: &'g ConceptGraph,
    node_id: &str,
) -> Vec<(String, EdgeKind)> {
    let mut deps: Vec<(String, EdgeKind)> = Vec::new();

    // Inbound DerivesFrom: the node is the `to` end; we want the `from` nodes.
    for edge in graph.edges_to(node_id) {
        if edge.kind == EdgeKind::DerivesFrom {
            deps.push((edge.from.clone(), EdgeKind::DerivesFrom));
        }
    }

    // Outbound AggregatesVia and FiltersBy
    for edge in graph.edges_from(node_id) {
        if edge.kind == EdgeKind::AggregatesVia || edge.kind == EdgeKind::FiltersBy {
            deps.push((edge.to.clone(), edge.kind.clone()));
        }
    }

    deps
}

fn edge_kind_name(k: &EdgeKind) -> String {
    match k {
        EdgeKind::DerivesFrom => "DerivesFrom".to_string(),
        EdgeKind::AggregatesVia => "AggregatesVia".to_string(),
        EdgeKind::FiltersBy => "FiltersBy".to_string(),
        EdgeKind::TimeShifts => "TimeShifts".to_string(),
        EdgeKind::RelatedTo => "RelatedTo".to_string(),
        EdgeKind::LevelOf => "LevelOf".to_string(),
        EdgeKind::ParentOf => "ParentOf".to_string(),
    }
}

/// BFS from target node; collect all paths up to max_depth hops.
/// Each path is (sequence_of_node_ids, sequence_of_edge_kinds).
fn bfs_paths(
    graph: &ConceptGraph,
    start: &str,
    max_depth: usize,
) -> Vec<(Vec<String>, Vec<EdgeKind>)> {
    // Queue entries: (path_nodes, path_edge_kinds, visited_in_this_path)
    let mut queue: VecDeque<(Vec<String>, Vec<EdgeKind>, HashSet<String>)> = VecDeque::new();
    let mut result: Vec<(Vec<String>, Vec<EdgeKind>)> = Vec::new();

    let mut initial_visited = HashSet::new();
    initial_visited.insert(start.to_string());
    queue.push_back((vec![start.to_string()], vec![], initial_visited));

    while let Some((path, edge_kinds, visited)) = queue.pop_front() {
        let current = path.last().unwrap();
        let depth = path.len() - 1; // number of edges traversed so far

        if depth >= max_depth {
            // Record this path if it has at least one hop.
            if path.len() >= 2 {
                result.push((path, edge_kinds));
            }
            continue;
        }

        let deps = dependency_edges(graph, current);
        if deps.is_empty() {
            // Leaf node — record if path has content.
            if path.len() >= 2 {
                result.push((path, edge_kinds));
            }
            continue;
        }

        let mut expanded = false;
        for (neighbor_id, ek) in deps {
            if visited.contains(&neighbor_id) {
                continue; // cycle guard
            }
            expanded = true;
            let mut new_path = path.clone();
            new_path.push(neighbor_id.clone());
            let mut new_edges = edge_kinds.clone();
            new_edges.push(ek);
            let mut new_visited = visited.clone();
            new_visited.insert(neighbor_id);
            queue.push_back((new_path, new_edges, new_visited));
        }

        if !expanded && path.len() >= 2 {
            result.push((path, edge_kinds));
        }
    }

    result
}

/// Main entry point: run the causal tracer.
pub fn run_tracer(
    graph: &ConceptGraph,
    summary_a: &DatasetSummary,
    summary_b: &DatasetSummary,
    config: &TracerConfig,
) -> Result<TracerOutput, TracerError> {
    // AC6: target not found
    let target_node = graph
        .nodes()
        .into_iter()
        .find(|n| n.label == config.target || n.id == config.target)
        .ok_or(TracerError::TargetNotFound)?;

    let target_id = target_node.id.clone();
    let target_label = target_node.label.clone();

    // Compute target delta
    let mean_a = node_mean(summary_a, &target_id, &target_label);
    let mean_b = node_mean(summary_b, &target_id, &target_label);
    let target_delta = match (mean_a, mean_b) {
        (Some(a), Some(b)) => compute_delta(a, b),
        _ => None,
    };

    // BFS traversal
    let raw_paths = bfs_paths(graph, &target_id, config.max_depth);

    // Score each path
    struct ScoredPath {
        path_labels: Vec<String>,
        path_edge_kinds: Vec<String>,
        corroboration: Corroboration,
        intermediate_deltas: HashMap<String, f64>,
        confidence: Confidence,
        depth: usize,
        max_abs_intermediate_delta: f64,
    }

    let mut scored: Vec<ScoredPath> = raw_paths
        .into_iter()
        .map(|(path_ids, edge_kinds)| {
            let depth = path_ids.len() - 1; // edges

            // Resolve node labels
            let path_labels: Vec<String> = path_ids
                .iter()
                .map(|id| {
                    graph
                        .node(id)
                        .map(|n| n.label.clone())
                        .unwrap_or_else(|| id.clone())
                })
                .collect();

            // Intermediate nodes (exclude the target itself = first node)
            let mut intermediate_deltas: HashMap<String, f64> = HashMap::new();
            let mut any_corroborated = false;

            for (i, node_id) in path_ids.iter().enumerate().skip(1) {
                let node_label = path_labels[i].clone();
                let ma = node_mean(summary_a, node_id, &node_label);
                let mb = node_mean(summary_b, node_id, &node_label);
                if let (Some(a), Some(b)) = (ma, mb) {
                    if let Some(d) = compute_delta(a, b) {
                        // Same sign as target delta = corroborated
                        if let Some(td) = target_delta {
                            if (d > 0.0 && td > 0.0) || (d < 0.0 && td < 0.0) {
                                any_corroborated = true;
                            }
                        }
                        intermediate_deltas.insert(node_label, d);
                    }
                }
            }

            let corroboration = if any_corroborated {
                Corroboration::Corroborated
            } else {
                Corroboration::StructuralOnly
            };

            let max_abs = intermediate_deltas
                .values()
                .map(|v| v.abs())
                .fold(0.0_f64, f64::max);

            let confidence = match (&corroboration, depth) {
                (Corroboration::Corroborated, d) if d <= 2 => Confidence::High,
                (Corroboration::Corroborated, _) => Confidence::Medium,
                (Corroboration::StructuralOnly, d) if d <= 2 => Confidence::Medium,
                (Corroboration::StructuralOnly, _) => Confidence::Low,
            };

            let ek_names: Vec<String> = edge_kinds.iter().map(edge_kind_name).collect();

            ScoredPath {
                path_labels,
                path_edge_kinds: ek_names,
                corroboration,
                intermediate_deltas,
                confidence,
                depth,
                max_abs_intermediate_delta: max_abs,
            }
        })
        .collect();

    // Sort: corroborated first, shorter paths, larger intermediate delta
    scored.sort_by(|a, b| {
        // Corroboration rank
        let corr_a = if a.corroboration == Corroboration::Corroborated { 0 } else { 1 };
        let corr_b = if b.corroboration == Corroboration::Corroborated { 0 } else { 1 };
        corr_a
            .cmp(&corr_b)
            .then(a.depth.cmp(&b.depth))
            .then(
                b.max_abs_intermediate_delta
                    .partial_cmp(&a.max_abs_intermediate_delta)
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
    });

    // Take top-k and assign ranks
    let causal_paths: Vec<CausalPath> = scored
        .into_iter()
        .take(config.top_k)
        .enumerate()
        .map(|(i, sp)| CausalPath {
            rank: i + 1,
            path: sp.path_labels,
            path_edge_kinds: sp.path_edge_kinds,
            corroboration: sp.corroboration,
            intermediate_deltas: sp.intermediate_deltas,
            confidence: sp.confidence,
        })
        .collect();

    Ok(TracerOutput::new(target_label, target_delta, causal_paths))
}
