// AC1: Given a concept graph where Total Store Sales → DerivesFrom → Store Sales Amount,
// and handle-A/B summaries where both measures show the same sign of delta,
// the top path includes ["Total Store Sales", "Store Sales Amount"] with corroboration: "corroborated".

use std::collections::HashMap;
use mcp_causal_tracer::{run_tracer, ColumnStats, Corroboration, DatasetSummary, TracerConfig};
use mcp_concept_graph::{ConceptGraph, Edge, EdgeKind, Node, NodeKind};

fn build_graph() -> ConceptGraph {
    let mut g = ConceptGraph::new();
    g.add_node(Node::new("total_store_sales", "Total Store Sales", NodeKind::Measure));
    g.add_node(Node::new("store_sales_amount", "Store Sales Amount", NodeKind::Measure));
    // "Total Store Sales derives from Store Sales Amount"
    // In graph terms: store_sales_amount → DerivesFrom → total_store_sales
    // (store_sales_amount is the `from` node, total_store_sales is the `to` node)
    g.add_edge(Edge::new("store_sales_amount", "total_store_sales", EdgeKind::DerivesFrom));
    g
}

fn make_stats(mean: f64) -> ColumnStats {
    ColumnStats { mean: Some(mean), min: None, max: None, sum: None, distinct: None }
}

fn summary(handle_id: &str, tss_mean: f64, ssa_mean: f64) -> DatasetSummary {
    let mut stats = HashMap::new();
    stats.insert("Total Store Sales".to_string(), make_stats(tss_mean));
    stats.insert("Store Sales Amount".to_string(), make_stats(ssa_mean));
    DatasetSummary {
        handle_id: handle_id.to_string(),
        row_count: None,
        columns: vec![],
        stats,
    }
}

#[test]
fn test_ac1_corroborated_path() {
    let graph = build_graph();
    // Both measures decline (same sign delta).
    let a = summary("handle-a", 1_200_000.0, 1_100_000.0);
    let b = summary("handle-b", 1_056_000.0, 968_000.0); // ~-12% and ~-12%
    let config = TracerConfig {
        target: "Total Store Sales".to_string(),
        max_depth: 4,
        top_k: 10,
    };
    let output = run_tracer(&graph, &a, &b, &config).expect("should succeed");

    assert_eq!(output.evidence_type, "structural");
    assert!(!output.causal_paths.is_empty(), "should have at least one path");

    let top = &output.causal_paths[0];
    assert_eq!(top.rank, 1);
    assert_eq!(top.path[0], "Total Store Sales");
    assert_eq!(top.path[1], "Store Sales Amount");
    assert_eq!(top.corroboration, Corroboration::Corroborated);
}
