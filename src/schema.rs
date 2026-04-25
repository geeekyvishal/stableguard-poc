// stableguard/src/schema.rs
//
// Event schema v1 — canonical event types for Stable Channels replay.
// Modeled after the real StableChannel struct and stability logic in
// stable-channels/src/types.rs and stable-channels/src/stable.rs.

use serde::{Deserialize, Serialize};

/// Schema version for forward compatibility.
pub const SCHEMA_VERSION: u16 = 1;

// ────────────────────────────────────────────────────────────────────
// Event envelope
// ────────────────────────────────────────────────────────────────────

/// Every journal entry is wrapped in this envelope.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JournalEvent {
    /// Monotonically increasing sequence number within a trace.
    pub sequence: u64,
    /// Unix-millis timestamp (deterministic during replay).
    pub timestamp_ms: u64,
    /// Schema version tag.
    pub schema_version: u16,
    /// SHA-256 hex of the previous entry (all zeros for the first).
    pub prev_hash: String,
    /// The event payload.
    pub payload: EventPayload,
}

// ────────────────────────────────────────────────────────────────────
// Payloads — mirrors real Stable Channels event classes
// ────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum EventPayload {
    /// A BTC/USD price update arrived.
    PriceUpdate {
        /// Price in USD (e.g. 97_500.0).
        rate_usd: f64,
    },

    /// A Lightning payment was sent (stability payment or user-initiated).
    PaymentSent {
        payment_id: String,
        amount_msat: u64,
        /// "stability" | "user" | "forwarded"
        reason: String,
    },

    /// A Lightning payment was received.
    PaymentReceived {
        payment_id: String,
        amount_msat: u64,
    },

    /// A payment reached a terminal state.
    PaymentFinalized {
        payment_id: String,
        /// Must be exactly "success" or "failed".
        status: String,
    },

    /// Balance snapshot after an update (mirrors update_balances output).
    BalanceUpdate {
        /// Stable receiver sats (our_balance on user side).
        receiver_sats: u64,
        /// Stable provider sats.
        provider_sats: u64,
        /// Current expected_usd (the target).
        expected_usd_cents: i64,
        /// Sats backing the stable portion.
        backing_sats: u64,
        /// Native (non-stable) sats.
        native_sats: u64,
        /// Price used for this snapshot.
        price_usd: f64,
    },

    /// A stability check was performed (mirrors check_stability).
    StabilityCheck {
        expected_usd_cents: i64,
        stable_usd_value_cents: i64,
        percent_from_par: f64,
        action: String,
    },

    /// A trade was applied (buy/sell USD).
    TradeApplied {
        old_expected_usd_cents: i64,
        new_expected_usd_cents: i64,
        price_usd: f64,
    },

    /// Channel lifecycle event.
    ChannelEvent {
        channel_id: String,
        event_type: String,
    },
}
