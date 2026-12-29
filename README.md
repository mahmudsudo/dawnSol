# DAWN

DAWN is a chain-independent research framework for bounded-interval experiment design, reproducibility, and workload performance using synthetic fixtures.

## Workspace

- `dawn-core`: checked interval primitives.
- `dawn-fixtures`: deterministic synthetic scenarios.
- `dawn-bench`: benchmark records and a bounded synthetic arithmetic workload runner.
- `dawn-cli`: inspection and benchmark commands.

The benchmark runner measures thread scheduling and deterministic integer-arithmetic throughput. It does **not** enumerate interval candidates, perform cryptography, recover credentials, or interact with production wallets.

## Run locally

```bash
cargo test --workspace
cargo run -p dawn-cli -- info
cargo run --release -p dawn-cli -- bench
cargo run --release -p dawn-cli -- bench 4 1000000
```

The benchmark command accepts an optional worker count (1–256) and operations per worker (default: 100,000). Compare runs on the same machine and under similar system load. Checksums are deterministic for a given worker/operation configuration; elapsed time is expected to vary.

## Research discipline

Keep theoretical complexity claims separate from empirical measurements. Record machine details, compiler version, build profile, workload parameters, and repeated-run distributions before drawing performance conclusions. Synthetic scheduler measurements are not evidence of cryptographic search performance.

## Explicit exclusions

This project does not provide production wallet credential recovery, chain-specific private-key search, transaction signing, or asset transfers. Public-chain data parsing and synthetic test fixtures may be added independently of any credential-recovery workflow.
