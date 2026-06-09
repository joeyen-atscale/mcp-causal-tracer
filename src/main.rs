// mcp-causal-tracer — CLI entry point

use std::path::PathBuf;
use std::process;

use clap::Parser;
use mcp_causal_tracer::{run_tracer, DatasetSummary, TracerConfig, TracerError};
use mcp_concept_graph::ConceptGraph;

#[derive(Parser, Debug)]
#[command(
    name = "mcp-causal-tracer",
    about = "Traverse the concept graph to explain metric deltas via structural derivation paths"
)]
struct Args {
    /// Path to concept-graph JSON (from mcp-concept-graph to_json())
    #[arg(long)]
    graph: PathBuf,

    /// Target measure name to explain (display name or unique_name)
    #[arg(long)]
    target: String,

    /// Path to DatasetSummary JSON for period/segment A
    #[arg(long = "handle-a")]
    handle_a: PathBuf,

    /// Path to DatasetSummary JSON for period/segment B
    #[arg(long = "handle-b")]
    handle_b: PathBuf,

    /// Maximum hops from target (default 4)
    #[arg(long = "max-depth", default_value_t = 4)]
    max_depth: usize,

    /// Return top K paths (default 10)
    #[arg(long = "top-k", default_value_t = 10)]
    top_k: usize,

    /// Output format: json (default) or human
    #[arg(long, default_value = "json")]
    format: String,
}

fn main() {
    let args = Args::parse();

    // Load graph
    let graph_str = match std::fs::read_to_string(&args.graph) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Error reading graph file: {e}");
            process::exit(1);
        }
    };
    let graph_json: serde_json::Value = match serde_json::from_str(&graph_str) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("Error parsing graph JSON: {e}");
            process::exit(1);
        }
    };
    let graph = ConceptGraph::from_json(&graph_json);

    // Load summaries
    let summary_a: DatasetSummary = match load_summary(&args.handle_a) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Error loading handle-a: {e}");
            process::exit(1);
        }
    };
    let summary_b: DatasetSummary = match load_summary(&args.handle_b) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Error loading handle-b: {e}");
            process::exit(1);
        }
    };

    let config = TracerConfig {
        target: args.target,
        max_depth: args.max_depth,
        top_k: args.top_k,
    };

    match run_tracer(&graph, &summary_a, &summary_b, &config) {
        Ok(output) => {
            if args.format == "human" {
                print_human(&output);
            } else {
                println!("{}", serde_json::to_string_pretty(&output).unwrap());
            }
        }
        Err(TracerError::TargetNotFound) => {
            let err = serde_json::json!({"error": "target not found in concept graph"});
            println!("{}", serde_json::to_string_pretty(&err).unwrap());
            process::exit(1);
        }
    }
}

fn load_summary(path: &PathBuf) -> Result<DatasetSummary, Box<dyn std::error::Error>> {
    let s = std::fs::read_to_string(path)?;
    let v: serde_json::Value = serde_json::from_str(&s)?;
    // Try deserializing directly; also support nested "summary" key
    let summary: DatasetSummary = serde_json::from_value(v)?;
    Ok(summary)
}

fn print_human(output: &mcp_causal_tracer::TracerOutput) {
    println!("Target: {}", output.target);
    if let Some(d) = output.delta_fraction {
        println!("Delta:  {:.1}%", d * 100.0);
    } else {
        println!("Delta:  (no data)");
    }
    println!("Evidence type: {}", output.evidence_type);
    println!("Note: {}", output.analysis_note);
    println!();
    for path in &output.causal_paths {
        println!(
            "  #{} [{}] {:?} ({} hops)",
            path.rank,
            match path.corroboration {
                mcp_causal_tracer::Corroboration::Corroborated => "corroborated",
                mcp_causal_tracer::Corroboration::StructuralOnly => "structural_only",
            },
            path.path.join(" → "),
            path.path.len() - 1,
        );
        for (k, v) in &path.intermediate_deltas {
            println!("       {} delta: {:.1}%", k, v * 100.0);
        }
    }
}
