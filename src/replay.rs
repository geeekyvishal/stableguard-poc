// stableguard/src/replay.rs
//
// Deterministic replay engine — processes a JSONL trace and builds
// the expected state step by step.

use crate::schema::{EventPayload, JournalEvent};
use crate::state::ReplayState;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;

/// Result of replaying a trace.
pub struct ReplayResult {
    pub final_state: ReplayState,
    pub events_processed: u64,
    pub hash_chain_valid: bool,
}

/// Replay a JSONL trace file and return the resulting state.
pub fn replay_trace(path: &Path) -> Result<ReplayResult, String> {
    let file = fs::File::open(path).map_err(|e| format!("Cannot open trace: {e}"))?;
    let reader = BufReader::new(file);

    let mut state = ReplayState::default();
    let mut prev_hash = "0".repeat(64); // genesis
    let mut hash_chain_valid = true;

    for (line_no, line) in reader.lines().enumerate() {
        let line = line.map_err(|e| format!("Read error at line {}: {e}", line_no + 1))?;
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        let event: JournalEvent = serde_json::from_str(trimmed)
            .map_err(|e| format!("Parse error at line {}: {e}", line_no + 1))?;

        // ── Verify hash chain ──────────────────────────────────
        if event.prev_hash != prev_hash {
            hash_chain_valid = false;
        }
        prev_hash = sha256_hex(trimmed);

        // ── Apply event to state ───────────────────────────────
        apply_event(&mut state, &event);
        state.events_processed += 1;
    }

    let events_processed = state.events_processed;
    Ok(ReplayResult {
        final_state: state,
        events_processed,
        hash_chain_valid,
    })
}

/// Apply a single event to the replay state.
fn apply_event(state: &mut ReplayState, event: &JournalEvent) {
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

        EventPayload::PaymentSent {
            payment_id,
            amount_msat: _,
            reason: _,
        } => {
            state
                .payment_states
                .entry(payment_id.clone())
                .or_insert_with(|| "pending".to_string());
        }

        EventPayload::PaymentReceived {
            payment_id,
            amount_msat: _,
        } => {
            state
                .payment_states
                .entry(payment_id.clone())
                .or_insert_with(|| "pending".to_string());
        }

        EventPayload::PaymentFinalized {
            payment_id,
            status,
        } => {
            state
                .payment_states
                .insert(payment_id.clone(), status.clone());
        }

        EventPayload::StabilityCheck { .. } => {
            // Informational — no state mutation during replay.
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

        EventPayload::ChannelEvent { .. } => {
            // Channel lifecycle — no accounting mutation in v1.
        }
    }
}

/// Compute SHA-256 hex digest of a string.
fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    format!("{:x}", hasher.finalize())
}
