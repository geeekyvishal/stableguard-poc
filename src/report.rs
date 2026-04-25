// stableguard/src/report.rs
//
// Structured report output — JSON and human-readable summary.

use crate::invariants::Violation;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct ReplayReport {
    pub trace_file: String,
    pub events_processed: u64,
    pub hash_chain_valid: bool,
    pub invariants_checked: usize,
    pub invariants_passed: usize,
    pub invariants_failed: usize,
    pub violations: Vec<Violation>,
    pub result: String, // "PASS" | "FAIL"
}

impl ReplayReport {
    pub fn new(
        trace_file: String,
        events_processed: u64,
        hash_chain_valid: bool,
        invariants_checked: usize,
        violations: Vec<Violation>,
    ) -> Self {
        let failed = violations.len();
        let passed = invariants_checked - failed.min(invariants_checked);
        let result = if violations.is_empty() && hash_chain_valid {
            "PASS"
        } else {
            "FAIL"
        };

        Self {
            trace_file,
            events_processed,
            hash_chain_valid,
            invariants_checked,
            invariants_passed: passed,
            invariants_failed: failed,
            violations,
            result: result.to_string(),
        }
    }

    /// Emit as pretty JSON.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap()
    }

    /// Emit as human-readable summary.
    pub fn to_summary(&self) -> String {
        let mut out = String::new();
        out.push_str("╔══════════════════════════════════════════════╗\n");
        out.push_str("║        StableGuard — Replay Report          ║\n");
        out.push_str("╚══════════════════════════════════════════════╝\n\n");

        out.push_str(&format!("  Trace:              {}\n", self.trace_file));
        out.push_str(&format!("  Events processed:   {}\n", self.events_processed));
        out.push_str(&format!(
            "  Hash chain:         {}\n",
            if self.hash_chain_valid { "✅ valid" } else { "❌ broken" }
        ));
        out.push_str(&format!(
            "  Invariants:         {} passed, {} failed (of {})\n",
            self.invariants_passed, self.invariants_failed, self.invariants_checked
        ));

        let icon = if self.result == "PASS" { "✅" } else { "❌" };
        out.push_str(&format!("\n  Result:             {} {}\n", icon, self.result));

        if !self.violations.is_empty() {
            out.push_str("\n  ── Violations ──────────────────────────────\n");
            for v in &self.violations {
                out.push_str(&format!(
                    "  [{} | {}] {}: {}\n",
                    v.invariant_id,
                    v.severity.to_uppercase(),
                    v.invariant_name,
                    v.message,
                ));
                if let Some(seq) = v.at_sequence {
                    out.push_str(&format!("      at event sequence: {}\n", seq));
                }
            }
        }

        out
    }
}
