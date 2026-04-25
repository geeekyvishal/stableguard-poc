// stableguard/src/main.rs
//
// CLI entrypoint: `stableguard replay --trace <path> [--output <path>]`

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process;

use stableguard::invariants::InvariantEngine;
use stableguard::replay::replay_trace;
use stableguard::report::ReplayReport;
use stableguard::schema::JournalEvent;
use stableguard::state::ReplayState;

use std::fs;
use std::io::{BufRead, BufReader};

#[derive(Parser)]
#[command(
    name = "stableguard",
    version = "0.1.0",
    about = "Deterministic event replay & state reconciliation for Stable Channels"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Replay a JSONL event trace and check invariants
    Replay {
        /// Path to the JSONL trace file
        #[arg(short, long)]
        trace: PathBuf,

        /// Output report file (JSON). Prints to stdout if omitted.
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Also print human-readable summary to stderr
        #[arg(long, default_value_t = true)]
        summary: bool,

        /// Exit with code 1 on any violation of this severity or higher
        #[arg(long, default_value = "critical")]
        fail_on: String,
    },
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Replay {
            trace,
            output,
            summary,
            fail_on,
        } => {
            // ── 1. Replay the trace ────────────────────────────
            let replay_result = match replay_trace(&trace) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("❌ Replay failed: {e}");
                    process::exit(2);
                }
            };

            // ── 2. Run invariants per-event ────────────────────
            let engine = InvariantEngine::default_suite();
            let mut all_violations = Vec::new();

            // Re-read trace for per-event invariant checks
            // (in production this would be integrated into the replay loop)
            let file = fs::File::open(&trace).expect("trace file already verified");
            let reader = BufReader::new(file);
            let mut running_state = ReplayState::default();

            for line in reader.lines() {
                let line = line.expect("read error");
                let trimmed = line.trim();
                if trimmed.is_empty() || trimmed.starts_with('#') {
                    continue;
                }
                let event: JournalEvent =
                    serde_json::from_str(trimmed).expect("parse error");

                // Apply event to running state (simplified — mirrors replay.rs)
                apply_event_simple(&mut running_state, &event);

                let violations = engine.check_transition(&running_state, &event);
                all_violations.extend(violations);
            }

            // ── 3. Final-state invariant checks ────────────────
            let final_violations = engine.check_final(&replay_result.final_state);
            all_violations.extend(final_violations);

            // ── 4. Build report ────────────────────────────────
            let report = ReplayReport::new(
                trace.display().to_string(),
                replay_result.events_processed,
                replay_result.hash_chain_valid,
                engine.invariants.len(),
                all_violations,
            );

            // ── 5. Output ──────────────────────────────────────
            let json = report.to_json();

            if let Some(out_path) = output {
                fs::write(&out_path, &json).expect("failed to write report");
                eprintln!("📄 Report written to {}", out_path.display());
            } else {
                println!("{json}");
            }

            if summary {
                eprintln!("{}", report.to_summary());
            }

            // ── 6. Exit code ───────────────────────────────────
            let should_fail = report
                .violations
                .iter()
                .any(|v| v.severity == fail_on || v.severity == "critical");

            if should_fail || !report.hash_chain_valid {
                process::exit(1);
            }
        }
    }
}

/// Minimal event application for the per-event invariant pass.
fn apply_event_simple(state: &mut ReplayState, event: &JournalEvent) {
    use stableguard::schema::EventPayload;

    match &event.payload {
        EventPayload::PriceUpdate { rate_usd } => {
            state.latest_price = *rate_usd;
        }
        EventPayload::BalanceUpdate {
            receiver_sats,
            provider_sats,
            expected_usd_cents,
            backing_sats,
            native_sats,
            price_usd,
        } => {
            state.receiver_sats = *receiver_sats;
            state.provider_sats = *provider_sats;
            state.expected_usd_cents = *expected_usd_cents;
            state.backing_sats = *backing_sats;
            state.native_sats = *native_sats;
            state.latest_price = *price_usd;
        }
        EventPayload::PaymentSent { payment_id, .. } => {
            state
                .payment_states
                .entry(payment_id.clone())
                .or_insert_with(|| "pending".to_string());
        }
        EventPayload::PaymentReceived { payment_id, .. } => {
            state
                .payment_states
                .entry(payment_id.clone())
                .or_insert_with(|| "pending".to_string());
        }
        EventPayload::PaymentFinalized { payment_id, status } => {
            state
                .payment_states
                .insert(payment_id.clone(), status.clone());
        }
        EventPayload::TradeApplied {
            new_expected_usd_cents,
            price_usd,
            ..
        } => {
            state.expected_usd_cents = *new_expected_usd_cents;
            if *price_usd > 0.0 {
                let btc_amount = (*new_expected_usd_cents as f64 / 100.0) / price_usd;
                state.backing_sats = (btc_amount * 100_000_000.0) as u64;
                state.native_sats = state.receiver_sats.saturating_sub(state.backing_sats);
            }
        }
        _ => {}
    }
    state.events_processed += 1;
}
