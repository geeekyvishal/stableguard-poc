# StableGuard PoC

**Deterministic Event Replay & State Reconciliation for Stable Channels**

A proof-of-concept reliability tool that captures Stable Channels event traces, replays them deterministically, and verifies accounting invariants.

## Quick Start

```bash
# Build
cargo build --release

# Generate sample fixtures (with proper hash chains)
cargo run --release --bin gen_fixtures

# Replay happy path (should PASS)
cargo run --release -- replay --trace fixtures/traces/happy_payment.jsonl

# Replay bad trace (should FAIL with INV-001 violation)
cargo run --release -- replay --trace fixtures/traces/negative_balance.jsonl

# Save report to file
cargo run --release -- replay \
  --trace fixtures/traces/happy_payment.jsonl \
  --output report.json
```

## What It Does

1. **Reads** a JSONL event trace (payment events, balance updates, price changes, stability checks)
2. **Replays** events through a deterministic state machine, verifying the hash chain
3. **Checks** 3 invariants at every state transition:
   - **INV-001**: No negative balances (sats ≥ 0, expected_usd ≥ 0, backing ≤ receiver)
   - **INV-002**: USD drift stays within tolerance (|expected - actual| ≤ $1.00)
   - **INV-003**: Payment terminal states are valid and final (success XOR failed)
4. **Emits** a structured JSON report with pass/fail per invariant

## Sample Output

```
╔══════════════════════════════════════════════╗
║        StableGuard — Replay Report          ║
╚══════════════════════════════════════════════╝

  Trace:              fixtures/traces/happy_payment.jsonl
  Events processed:   10
  Hash chain:         ✅ valid
  Invariants:         3 passed, 0 failed (of 3)

  Result:             ✅ PASS
```

## CI Integration

Every PR runs the replay suite via GitHub Actions:
- Happy path must PASS
- Bad traces must correctly FAIL with the expected violations
- Reports are uploaded as CI artifacts

## Architecture

```
src/
├── schema.rs       — Event schema v1 (mirrors Stable Channels types)
├── state.rs        — Replay state (accounting fields)
├── replay.rs       — Deterministic replay engine + hash chain verification
├── invariants.rs   — INV-001..003 definitions + evaluation engine
├── report.rs       — JSON + human-readable report output
├── main.rs         — CLI entrypoint (clap)
└── bin/
    └── gen_fixtures.rs — Generate sample traces with hash chains
```

## Relation to Stable Channels

The event schema and invariants are modeled directly from the [stable-channels](https://github.com/nicklabs/stable-channels) codebase:
- `StableChannel` struct fields → `ReplayState` fields
- `check_stability()` logic → `INV-002` drift tolerance check
- `Bitcoin::sub` saturating behavior → `INV-001` balance check
- Payment lifecycle → `INV-003` finality check

## License

MIT
