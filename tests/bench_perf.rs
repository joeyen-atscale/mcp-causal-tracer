// AC7 (SHOULD): On a 500-node graph with depth 4 traversal and 50 paths to rank,
// completes in under 200ms.

use std::collections::HashMap;
use std::time::Instant;

use mcp_causal_tracer::{run_tracer, ColumnStats, DatasetSummary, TracerConfig};
use mcp_concept_graph::{ConceptGraph, Edge, EdgeKind, Node, NodeKind};

/// Build a wide graph: 1 root, 10 direct children each with 10 grandchildren,
/// for a total of 1 + 10 + 490 = 501 nodes.
/// Root depends on 10 children (inbound DerivesFrom).
/// Each child depends on ~49 grandchildren via AggregatesVia.
fn build_large_graph() -> ConceptGraph {
    let mut g = ConceptGraph::new();
    g.add_node(Node::new("root", "Root Measure", NodeKind::Measure));

    for i in 0..10_usize {
        let child_id = format!("child_{i}");
        let child_label = format!("Child Measure {i}");
        g.add_node(Node::new(&child_id, &child_label, NodeKind::Measure));
        // child derives-from root (child is `from`, root is `to`)
        g.add_edge(Edge::new(&child_id, "root", EdgeKind::DerivesFrom));

        for j in 0..49_usize {
            let gc_id = format!("gc_{i}_{j}");
            let gc_label = format!("Grandchild {i} {j}");
            g.add_node(Node::new(&gc_id, &gc_label, NodeKind::DimensionLevel));
            // child aggregates via grandchild
            g.add_edge(Edge::new(&child_id, &gc_id, EdgeKind::AggregatesVia));
        }
    }

    g
}

fn make_summary(id: &str) -> DatasetSummary {
    // Give the root and all children real stats so some paths are corroborated.
    let mut stats: HashMap<String, ColumnStats> = HashMap::new();
    let stat = ColumnStats {
        mean: Some(1_000_000.0),
        min: Some(0.0),
        max: Some(5_000_000.0),
        sum: Some(100_000_000.0),
        distinct: Some(100),
    };
    stats.insert("Root Measure".to_string(), stat.clone());
    for i in 0..10_usize {
        stats.insert(format!("Child Measure {i}"), stat.clone());
    }
    DatasetSummary {
        handle_id: id.to_string(),
        row_count: Some(100),
        columns: vec![],
        stats,
    }
}

#[test]
#[ignore]
fn test_ac7_perf_500_nodes() {
    let graph = build_large_graph();
    // Verify we have roughly 500+ nodes
    assert!(graph.nodes().len() >= 490, "graph should have ~500 nodes");

    let a = make_summary("a");
    // b has slightly lower means to create a delta
    let b = {
        let mut s = make_summary("b");
        for stat in s.stats.values_mut() {
            if let Some(m) = stat.mean {
                stat.mean = Some(m * 0.88);
            }
        }
        s
    };

    let config = TracerConfig {
        target: "Root Measure".to_string(),
        max_depth: 4,
        top_k: 50,
    };

    let start = Instant::now();
    let output = run_tracer(&graph, &a, &b, &config).expect("should succeed");
    let elapsed = start.elapsed();

    println!("Elapsed: {:?}, paths returned: {}", elapsed, output.causal_paths.len());
    assert!(
        elapsed.as_millis() < 200,
        "Expected < 200ms but took {:?}",
        elapsed
    );
}
