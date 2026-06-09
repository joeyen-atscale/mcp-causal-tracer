# mcp-causal-tracer

Traverse the AtScale concept graph to explain metric deltas via structural derivation paths.

Every result is labeled `evidence_type: "structural"` — this is derivation-path
reasoning, not statistical causal inference.

## Usage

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

## Inputs

- `--graph`: concept graph JSON produced by `mcp-concept-graph`'s `to_json()`.
- `--target`: display name (label) or unique_name of the measure to explain.
- `--handle-a` / `--handle-b`: `DatasetSummary` JSON files from dh-spec for the
  two periods or segments being compared.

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

**Confidence levels:**
- `high` = corroborated + depth <= 2
- `medium` = corroborated + depth 3-4, or structural_only + depth <= 2
- `low` = structural_only + depth > 2

## Edge traversal

For a target measure, the tracer follows:
- **Inbound `DerivesFrom`** edges: finds nodes that the measure derives from.
- **Outbound `AggregatesVia`** edges: finds dimension/level dependencies.
- **Outbound `FiltersBy`** edges: finds filter dependencies.

## Exit codes

- `0`: success
- `1`: target not found in concept graph (`{"error": "target not found in concept graph"}`)

## Install

```sh
cargo build --release
cp target/release/mcp-causal-tracer ~/.local/bin/
```

## Dependencies

- `mcp-concept-graph` (path dep): attributed property graph of the AtScale semantic model
- `serde`, `serde_json`, `clap`

## Tests

```sh
cargo test           # AC1-AC6 (6 tests)
cargo test -- --include-ignored  # also runs AC7 perf bench
```
