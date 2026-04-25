// stableguard/src/state.rs
//
// Replay state — a minimal model of StableChannel accounting state
// that the replay engine mutates while processing events.

use std::collections::HashMap;

/// The state that the replay engine tracks.
///
/// Fields mirror the critical accounting fields from
/// `stable-channels/src/types.rs::StableChannel`.
#[derive(Debug, Clone)]
pub struct ReplayState {
    // ── Accounting ──────────────────────────────────────────────
    /// Target USD value (in cents to avoid float).
    pub expected_usd_cents: i64,
    /// Sats backing the stable portion.
    pub backing_sats: u64,
    /// Native (non-stable) sats.
    pub native_sats: u64,
    /// Total sats on the receiver side.
    pub receiver_sats: u64,
    /// Total sats on the provider side.
    pub provider_sats: u64,

    // ── Price ───────────────────────────────────────────────────
    /// Latest known BTC/USD price.
    pub latest_price: f64,

    // ── Payment tracking ───────────────────────────────────────
    /// payment_id → terminal status ("success" | "failed" | "pending")
    pub payment_states: HashMap<String, String>,

    // ── Metadata ───────────────────────────────────────────────
    /// Number of events processed.
    pub events_processed: u64,
}

impl Default for ReplayState {
    fn default() -> Self {
        Self {
            expected_usd_cents: 0,
            backing_sats: 0,
            native_sats: 0,
            receiver_sats: 0,
            provider_sats: 0,
            latest_price: 0.0,
            payment_states: HashMap::new(),
            events_processed: 0,
        }
    }
}

impl ReplayState {
    /// Compute the current USD value of the stable portion.
    pub fn stable_usd_value_cents(&self) -> i64 {
        if self.latest_price <= 0.0 {
            return 0;
        }
        let usd = (self.backing_sats as f64 / 100_000_000.0) * self.latest_price;
        (usd * 100.0).round() as i64
    }

    /// Compute drift in cents between expected and actual stable value.
    pub fn drift_cents(&self) -> i64 {
        self.stable_usd_value_cents() - self.expected_usd_cents
    }
}
