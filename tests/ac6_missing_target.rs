// AC6: If the target measure does not exist in the concept graph, exit 1 with
// "error": "target not found in concept graph".

use std::collections::HashMap;
use mcp_causal_tracer::{run_tracer, DatasetSummary, TracerConfig, TracerError};
use mcp_concept_graph::{ConceptGraph, Node, NodeKind};

fn empty_summary(id: &str) -> DatasetSummary {
    DatasetSummary {
        handle_id: id.to_string(),
        row_count: None,
        columns: vec![],
        stats: HashMap::new(),
    }
}

#[test]
fn test_ac6_target_not_found() {
    let mut graph = ConceptGraph::new();
    graph.add_node(Node::new("other", "Other Measure", NodeKind::Measure));

    let a = empty_summary("a");
    let b = empty_summary("b");
    let config = TracerConfig {
        target: "Nonexistent Measure".to_string(),
        max_depth: 4,
        top_k: 10,
    };

    let result = run_tracer(&graph, &a, &b, &config);
    match result {
        Err(TracerError::TargetNotFound) => {
            // Correct — verify error message
            assert_eq!(
                TracerError::TargetNotFound.to_string(),
                "target not found in concept graph"
            );
        }
        Ok(_) => panic!("Expected TargetNotFound error but got Ok"),
    }
}
