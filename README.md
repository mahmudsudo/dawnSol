# DAWN Research Engine

DAWN is a chain-independent framework for studying bounded-interval search properties and reproducible algorithm benchmarks using synthetic, non-production mathematical fixtures.

The original Dawn Solana challenge implementation remains available on `main`. This branch begins a research-oriented workspace refactor. It deliberately does not implement recovery of production wallet credentials, chain-specific private-key search, transaction signing, or asset transfers.

## Workspace

- `dawn-core`: validated interval and experiment metadata types.
- `dawn-bench`: benchmark measurements and machine-readable result structures.
- `dawn-fixtures`: deterministic, explicitly synthetic benchmark scenarios.
- `dawn-cli`: command-line entry point for inspecting fixtures and benchmark configuration.

## Build

```bash
cargo test --workspace
cargo build --release --workspace
cargo run -p dawn-cli -- info
```

## Research principles

1. Keep chain-specific encodings separate from mathematical experiment definitions.
2. Distinguish proven complexity bounds from empirical measurements.
3. Record operation counts, elapsed time, memory, worker count, and fixture identity.
4. Use reproducible synthetic fixtures; never use real wallet secrets or funded addresses as benchmark targets.
5. Do not infer a square-root-in-target-count speedup without an algorithm and experiment that establish it for the exact problem.

## Planned work

1. Add interval validation and serialization.
2. Define benchmark protocol and result schema.
3. Add small synthetic-group fixtures with known answers.
4. Implement safe, bounded toy experiments and compare independent versus shared bookkeeping costs.
5. Publish scaling reports and document the assumptions behind each result.

Ethereum and Bitcoin may later have separate public-data adapters for challenge metadata and address/public-key format validation. They must not be coupled to the core benchmark engine.
