# mcp-causal-tracer

Explains why a metric moved between two periods by walking the AtScale concept graph from the metric back through what it's built from — and ranking the derivation paths whose components moved the same way.

## Why it exists

"Store sales dropped 12% — why?" is the first question after any number changes, and the slowest to answer by hand. The honest version of the answer is structural: a measure is derived from other measures, aggregated over dimensions, narrowed by filters, and the drop lives somewhere in that derivation. The concept graph already encodes those relationships. So instead of guessing, you can traverse: start at the measure, follow what it depends on, and check which of those dependencies moved in the same direction over the same two periods.

That is what this tool does, and it is careful about what it does *not* do. A dependency moving the same way as its parent is a structural lead, not proof of cause — confounders, shared drivers, and coincidence all produce the same signal. Every result is labeled `evidence_type: "structural"` and carries the disclaimer verbatim. It tells you where to look, ranked by how plausible the path is; it does not claim statistical causation.

## Install

This crate depends on `mcp-concept-graph` as a path dependency (`../mcp-concept-graph`), so build it from a checkout that has the sibling crate alongside it:

```sh
cargo build --release
cp target/release/mcp-causal-tracer ~/.local/bin/
```

## Usage

You give it a concept graph, the measure to explain, and two `DatasetSummary` files — one per period or segment being compared.

```sh
mcp-causal-tracer \
  --graph        concept-graph.json     \
  --target       "Total Store Sales"    \
  --handle-a     summary-a.json         \
  --handle-b     summary-b.json         \
  [--max-depth   4]                     \
  [--top-k       10]                    \
  [--format      json|human]
```

| Flag | Meaning |
|------|---------|
| `--graph` | Concept graph JSON from `mcp-concept-graph`'s `to_json()`. |
| `--target` | The measure to explain — display label or `unique_name`. |
| `--handle-a` / `--handle-b` | `DatasetSummary` JSON (dh-spec shape) for the two periods/segments. Only `stats[*].mean` is read for the delta. |
| `--max-depth` | Maximum hops from the target. Default 4. |
| `--top-k` | Number of ranked paths to return. Default 10. |
| `--format` | `json` (default) or `human`. |

## Output

```json
{
  "target": "Total Store Sales",
  "delta_fraction": -0.12,
  "evidence_type": "structural",
  "analysis_note": "Results show structural derivation paths. Statistical causation requires additional analysis.",
  "causal_paths": [
    {
      "rank": 1,
      "path": ["Total Store Sales", "Store Sales Amount"],
      "path_edge_kinds": ["DerivesFrom"],
      "corroboration": "corroborated",
      "intermediate_deltas": {"Store Sales Amount": -0.11},
      "confidence": "high"
    }
  ]
}
```

The target's `delta_fraction` is `(mean_b − mean_a) / |mean_a|`, computed from the means in the two summaries; it is `null` when the target has no data in either summary or `mean_a` is zero.

## How it works

From the target node, the tracer walks the graph to find what the measure depends on:

- **inbound `DerivesFrom`** — measures this one is derived from;
- **outbound `AggregatesVia`** — the dimensions/levels it aggregates over;
- **outbound `FiltersBy`** — the filters that scope it.

It does a breadth-first walk up to `--max-depth` hops, guarding against cycles, and collects every path. For each path it looks up the same-period means of the intermediate nodes and computes their deltas. A path is **corroborated** when at least one intermediate node moved in the same direction as the target; otherwise it is **structural_only** — the dependency is real in the graph, but the data can't confirm it moved with the target.

Paths are then ranked: corroborated before structural-only, shorter before longer, larger intermediate movement before smaller. The top `--top-k` come back ranked.

`confidence` summarizes corroboration and depth:

| | depth ≤ 2 | depth 3–4 |
|---|---|---|
| **corroborated** | high | medium |
| **structural_only** | medium | low |

## Exit codes

- `0` — success.
- `1` — target not found in the concept graph; prints `{"error": "target not found in concept graph"}`.

## Tests

Six acceptance tests cover corroboration, structural-only labeling, the verbatim evidence disclaimer, depth and top-k limits, and the missing-target error. A seventh (ignored by default) checks traversal stays under 200ms on a ~500-node graph.

```sh
cargo test                       # AC1–AC6
cargo test -- --include-ignored  # also runs the perf bench
```

## Dependencies

- `mcp-concept-graph` (path dependency) — the attributed property graph of the AtScale semantic model that this tool traverses.
- `serde`, `serde_json`, `clap`.
