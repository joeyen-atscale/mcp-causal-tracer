// AC2: A path that exists in the graph but has no data in either handle summary
// (intermediate node unique_name not in either summary) is labeled structural_only.

use std::collections::HashMap;
use mcp_causal_tracer::{run_tracer, ColumnStats, Corroboration, DatasetSummary, TracerConfig};
use mcp_concept_graph::{ConceptGraph, Edge, EdgeKind, Node, NodeKind};

fn build_graph() -> ConceptGraph {
    let mut g = ConceptGraph::new();
    g.add_node(Node::new("total_store_sales", "Total Store Sales", NodeKind::Measure));
    g.add_node(Node::new("mystery_measure", "Mystery Measure", NodeKind::Measure));
    // mystery_measure is a dependency of total_store_sales
    g.add_edge(Edge::new("mystery_measure", "total_store_sales", EdgeKind::DerivesFrom));
    g
}

fn make_stats(mean: f64) -> ColumnStats {
    ColumnStats { mean: Some(mean), min: None, max: None, sum: None, distinct: None }
}

fn summary_without_mystery(handle_id: &str, tss_mean: f64) -> DatasetSummary {
    let mut stats = HashMap::new();
    // Only the target is in the summaries; mystery_measure is absent.
    stats.insert("Total Store Sales".to_string(), make_stats(tss_mean));
    DatasetSummary {
        handle_id: handle_id.to_string(),
        row_count: None,
        columns: vec![],
        stats,
    }
}

#[test]
fn test_ac2_structural_only() {
    let graph = build_graph();
    let a = summary_without_mystery("handle-a", 1_200_000.0);
    let b = summary_without_mystery("handle-b", 1_056_000.0);
    let config = TracerConfig {
        target: "Total Store Sales".to_string(),
        max_depth: 4,
        top_k: 10,
    };
    let output = run_tracer(&graph, &a, &b, &config).expect("should succeed");

    assert!(!output.causal_paths.is_empty(), "should have at least one path");
    let top = &output.causal_paths[0];
    assert_eq!(top.corroboration, Corroboration::StructuralOnly,
        "path with no intermediate data should be structural_only");
}
