// AC3: Every output record at the top level includes evidence_type: "structural"
// and analysis_note (the disclaimer string, verbatim).

use std::collections::HashMap;
use mcp_causal_tracer::{run_tracer, ColumnStats, DatasetSummary, TracerConfig};
use mcp_concept_graph::{ConceptGraph, Edge, EdgeKind, Node, NodeKind};

fn build_simple_graph() -> ConceptGraph {
    let mut g = ConceptGraph::new();
    g.add_node(Node::new("tss", "Total Store Sales", NodeKind::Measure));
    g.add_node(Node::new("ssa", "Store Sales Amount", NodeKind::Measure));
    g.add_edge(Edge::new("ssa", "tss", EdgeKind::DerivesFrom));
    g
}

fn make_summary(id: &str, mean: f64) -> DatasetSummary {
    let mut stats = HashMap::new();
    stats.insert(
        "Total Store Sales".to_string(),
        ColumnStats { mean: Some(mean), min: None, max: None, sum: None, distinct: None },
    );
    DatasetSummary { handle_id: id.to_string(), row_count: None, columns: vec![], stats }
}

#[test]
fn test_ac3_evidence_type_and_note() {
    let graph = build_simple_graph();
    let a = make_summary("a", 1_000_000.0);
    let b = make_summary("b", 880_000.0);
    let config = TracerConfig {
        target: "Total Store Sales".to_string(),
        max_depth: 4,
        top_k: 10,
    };
    let output = run_tracer(&graph, &a, &b, &config).expect("should succeed");

    assert_eq!(output.evidence_type, "structural");
    assert_eq!(
        output.analysis_note,
        "Results show structural derivation paths. Statistical causation requires additional analysis."
    );

    // Verify JSON serialization also contains the fields
    let json = serde_json::to_value(&output).unwrap();
    assert_eq!(json["evidence_type"], "structural");
    assert_eq!(
        json["analysis_note"],
        "Results show structural derivation paths. Statistical causation requires additional analysis."
    );
}
