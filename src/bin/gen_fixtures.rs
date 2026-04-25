// stableguard/src/bin/gen_fixtures.rs
//
// Generate sample JSONL trace fixtures with proper hash chains.
// Run: cargo run --bin gen_fixtures

use sha2::{Digest, Sha256};
use serde_json;
use stableguard::schema::{EventPayload, JournalEvent, SCHEMA_VERSION};
use std::fs;

fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    format!("{:x}", hasher.finalize())
}

fn build_trace(events: Vec<EventPayload>) -> Vec<String> {
    let mut lines = Vec::new();
    let mut prev_hash = "0".repeat(64);
    let base_ts: u64 = 1_700_000_000_000; // fixed epoch for determinism

    for (i, payload) in events.into_iter().enumerate() {
        let event = JournalEvent {
            sequence: i as u64,
            timestamp_ms: base_ts + (i as u64 * 1000),
            schema_version: SCHEMA_VERSION,
            prev_hash: prev_hash.clone(),
            payload,
        };
        let json = serde_json::to_string(&event).unwrap();
        prev_hash = sha256_hex(&json);
        lines.push(json);
    }
    lines
}

fn main() {
    fs::create_dir_all("fixtures/traces").unwrap();

    // ── 1. Happy path: normal payment cycle, all invariants pass ──
    // Uses small price moves that stay within $1.00 drift tolerance
    // backing_sats = expected_usd / price * 1e8
    // At $97,500: backing = 500/97500 * 1e8 = 512,820 sats (~$500.00)
    // At $97,550: 512,820 sats * $97,550 = $500.26 → drift = 26¢ (OK)
    let happy = build_trace(vec![
        EventPayload::PriceUpdate { rate_usd: 97_500.0 },
        EventPayload::BalanceUpdate {
            receiver_sats: 1_000_000,
            provider_sats: 2_000_000,
            expected_usd_cents: 50_000, // $500.00
            backing_sats: 512_820,      // $500 / $97,500 * 1e8
            native_sats: 487_180,
            price_usd: 97_500.0,
        },
        EventPayload::PaymentReceived {
            payment_id: "pay_recv_001".into(),
            amount_msat: 100_000_000,   // 100k sats received
        },
        EventPayload::BalanceUpdate {
            receiver_sats: 1_100_000,
            provider_sats: 1_900_000,
            expected_usd_cents: 50_000,
            backing_sats: 512_820,      // unchanged — incoming goes to native
            native_sats: 587_180,
            price_usd: 97_500.0,
        },
        EventPayload::PaymentFinalized {
            payment_id: "pay_recv_001".into(),
            status: "success".into(),
        },
        EventPayload::StabilityCheck {
            expected_usd_cents: 50_000,
            stable_usd_value_cents: 50_000,
            percent_from_par: 0.0,
            action: "STABLE".into(),
        },
        // Small price tick — drift stays under $1.00 tolerance
        EventPayload::PriceUpdate { rate_usd: 97_550.0 },
        EventPayload::BalanceUpdate {
            receiver_sats: 1_100_000,
            provider_sats: 1_900_000,
            expected_usd_cents: 50_000,
            backing_sats: 512_820,      // same backing, small price move
            native_sats: 587_180,
            price_usd: 97_550.0,        // 512820 * 97550/1e8 = $500.26 → 26¢ drift
        },
        EventPayload::StabilityCheck {
            expected_usd_cents: 50_000,
            stable_usd_value_cents: 50_026, // ~$500.26
            percent_from_par: 0.05,
            action: "STABLE".into(),
        },
        EventPayload::PaymentSent {
            payment_id: "pay_user_001".into(),
            amount_msat: 50_000_000,    // user sends 50k sats
            reason: "user".into(),
        },
        EventPayload::PaymentFinalized {
            payment_id: "pay_user_001".into(),
            status: "success".into(),
        },
    ]);
    let content = happy.join("\n") + "\n";
    fs::write("fixtures/traces/happy_payment.jsonl", &content).unwrap();
    println!("✅ Generated fixtures/traces/happy_payment.jsonl ({} events)", happy.len());

    // ── 2. Bad trace: negative balance violation ──
    let bad_balance = build_trace(vec![
        EventPayload::PriceUpdate { rate_usd: 95_000.0 },
        EventPayload::BalanceUpdate {
            receiver_sats: 500_000,
            provider_sats: 2_000_000,
            expected_usd_cents: -100, // ❌ negative expected_usd
            backing_sats: 500_000,
            native_sats: 0,
            price_usd: 95_000.0,
        },
    ]);
    let content = bad_balance.join("\n") + "\n";
    fs::write("fixtures/traces/negative_balance.jsonl", &content).unwrap();
    println!("✅ Generated fixtures/traces/negative_balance.jsonl ({} events)", bad_balance.len());

    // ── 3. Bad trace: excessive USD drift ──
    let bad_drift = build_trace(vec![
        EventPayload::PriceUpdate { rate_usd: 100_000.0 },
        EventPayload::BalanceUpdate {
            receiver_sats: 1_000_000,
            provider_sats: 2_000_000,
            expected_usd_cents: 50_000, // $500.00
            backing_sats: 500_000,       // exactly $500 at $100k
            native_sats: 500_000,
            price_usd: 100_000.0,
        },
        // Price crashes but backing_sats not updated → massive drift
        EventPayload::PriceUpdate { rate_usd: 80_000.0 },
        EventPayload::BalanceUpdate {
            receiver_sats: 1_000_000,
            provider_sats: 2_000_000,
            expected_usd_cents: 50_000,  // still expects $500
            backing_sats: 500_000,        // but 500k sats at $80k = $400
            native_sats: 500_000,
            price_usd: 80_000.0,
        },
    ]);
    let content = bad_drift.join("\n") + "\n";
    fs::write("fixtures/traces/excessive_drift.jsonl", &content).unwrap();
    println!("✅ Generated fixtures/traces/excessive_drift.jsonl ({} events)", bad_drift.len());

    // ── 4. Bad trace: invalid payment terminal state ──
    let bad_finality = build_trace(vec![
        EventPayload::PriceUpdate { rate_usd: 97_000.0 },
        EventPayload::PaymentSent {
            payment_id: "pay_001".into(),
            amount_msat: 50_000_000,
            reason: "user".into(),
        },
        EventPayload::PaymentFinalized {
            payment_id: "pay_001".into(),
            status: "maybe".into(), // ❌ invalid terminal state
        },
    ]);
    let content = bad_finality.join("\n") + "\n";
    fs::write("fixtures/traces/invalid_finality.jsonl", &content).unwrap();
    println!("✅ Generated fixtures/traces/invalid_finality.jsonl ({} events)", bad_finality.len());

    println!("\n🎉 All fixtures generated successfully!");
}
