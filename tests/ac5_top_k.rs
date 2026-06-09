// AC5: --top-k 3 returns at most 3 paths.

use std::collections::HashMap;
use mcp_causal_tracer::{run_tracer, DatasetSummary, TracerConfig};
use mcp_concept_graph::{ConceptGraph, Edge, EdgeKind, Node, NodeKind};

/// Build a star graph: A depends on B, C, D, E, F (5 branches)
fn build_star_graph() -> ConceptGraph {
    let mut g = ConceptGraph::new();
    g.add_node(Node::new("a", "Measure A", NodeKind::Measure));
    for name in &["b", "c", "d", "e", "f"] {
        g.add_node(Node::new(*name, &format!("Measure {}", name.to_uppercase()), NodeKind::Measure));
        g.add_edge(Edge::new(*name, "a", EdgeKind::DerivesFrom));
    }
    g
}

fn empty_summary(id: &str) -> DatasetSummary {
    DatasetSummary {
        handle_id: id.to_string(),
        row_count: None,
        columns: vec![],
        stats: HashMap::new(),
    }
}

#[test]
fn test_ac5_top_k_3() {
    let graph = build_star_graph();
    let a = empty_summary("a");
    let b = empty_summary("b");
    let config = TracerConfig {
        target: "Measure A".to_string(),
        max_depth: 4,
        top_k: 3,
    };
    let output = run_tracer(&graph, &a, &b, &config).expect("should succeed");

    assert!(
        output.causal_paths.len() <= 3,
        "top_k=3 should return at most 3 paths, got {}",
        output.causal_paths.len()
    );

    // Ranks should be sequential from 1
    for (i, p) in output.causal_paths.iter().enumerate() {
        assert_eq!(p.rank, i + 1);
    }
}
