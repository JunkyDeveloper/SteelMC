//! Vanilla `AnvilMenu` statics shared with the grindstone.

#[must_use]
/// Calculates repair cost
pub const fn calculate_increased_repair_cost(old_repair_cost: i32) -> i32 {
    old_repair_cost.saturating_mul(2).saturating_add(1)
}
