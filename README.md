# Dawn Solver

A local Rust CPU solver for the public BTC Puzzle **Dawn (level 07)** challenge. It reconstructs the supplied 16×16 snake-order clue, searches the 52 unknown Ed25519 seed bits, verifies the derived Solana public key, and can optionally transfer the challenge's classic-SPL wBTC balance using a separate local fee payer.

## Security and key handling

- Never paste either private key into chat, a website, an issue, or a pull request.
- The fee payer can be loaded from a local Solana CLI JSON keypair file, or entered as hex through a hidden terminal prompt.
- Hex input accepts either a 32-byte Ed25519 seed (64 hex characters) or a 64-byte Solana keypair (128 hex characters). An optional `0x` prefix is accepted. For 64-byte input, the public-key half is checked against the seed.
- The hex is read without terminal echo and is not written to disk, shell history, process arguments, or logs.
- When a candidate matches, the recovered keypair is written **before** any claim attempt to `dawn-recovered-keypair.json` (or the `--recovered-keypair` path).
- The file uses the standard 64-byte Solana keypair JSON format, is created with Unix permissions `0600`, and is never overwritten.
- If claiming is disabled or the transfer/confirmation fails, the recovered keypair file is retained.
- If the transfer is confirmed, the program attempts to remove the recovered keypair file. If removal fails, it prints a warning.
- Secret files and checkpoints are excluded by `.gitignore`. Do not force-add them.
- The candidate is checked against the exact public key before it is saved or used.
- The fee payer must be a different wallet and must have enough SOL for fees and possible ATA creation.

## Build (Linux)

```bash
cargo test --release
cargo build --release
```

## Search only

```bash
./target/release/dawn-solver --workers 0
```

The solver uses all available logical CPUs by default. It writes `dawn.checkpoint.json` after each chunk and resumes from that position on restart.

### Crash-safe checkpoints

Each checkpoint records the next candidate, number checked, format version, and a SHA-256 puzzle fingerprint/checksum. Updates use a unique temporary file in the same directory, write and flush the complete JSON, call `fsync` on the file, atomically rename it over the previous checkpoint, then `fsync` the parent directory. A crash during a write therefore leaves either the previous complete checkpoint or the new complete checkpoint; an interrupted chunk may be repeated, but committed work is not lost. Corrupt or mismatched checkpoints are rejected rather than silently restarted. Keep the checkpoint on a persistent local filesystem.

The default chunk is 1,048,576 candidates. Reduce `--chunk-size` for more frequent durable progress updates (at the cost of more filesystem writes), or increase it for less I/O. Example: `--chunk-size 262144`.

If a candidate is found, the recovered keypair is durably saved before progress advances beyond it. If the process is restarted with `--claim` and that saved keypair exists, it retries the claim directly instead of restarting the search.

## Search and claim

Fund a separate fee-payer wallet with enough SOL. Choose one of these methods.

**Option A: hidden hex prompt (recommended if copying from Phantom)**

```bash
./target/release/dawn-solver --workers 0 --claim --fee-payer-hex-prompt
```

The terminal will prompt for the key with input hidden. Paste the hex value and press Enter. Do not include quotes. The prompt accepts a 32-byte seed or a 64-byte Solana keypair encoded as hex.

**Option B: Solana CLI JSON keypair file**

```bash
chmod 600 ~/.config/solana/fee-payer.json
./target/release/dawn-solver --workers 0 --claim --fee-payer ~/.config/solana/fee-payer.json
```

If the transaction fails, the recovered keypair remains in `dawn-recovered-keypair.json`. If the transfer succeeds, the solver removes that file to reduce the risk of reusing the key.

## Search size and limitations

There are `2^52 = 4,503,599,627,370,496` candidates. This implementation performs one Ed25519 public-key derivation per candidate. It is a straightforward CPU search, not a GPU implementation, and makes no completion-time guarantee. Benchmark on the target machine before committing substantial compute resources.

## Encoding caveat

The clue supplied to the solver is 256 characters with 52 unknown positions. The code interprets it as snake traversal order and maps odd rows back into row-major seed positions. Verify this interpretation against the challenge's published encoding before a long run.
