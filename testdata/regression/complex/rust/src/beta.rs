//! Validation stage of the sample pipeline.
//!
//! `beta` validates orders before `alpha` settles them. To price a batch up
//! front it asks `alpha::settle_one` for a dry-run quote, which is the call
//! that closes the dependency cycle with `alpha`.

use crate::alpha::settle_one;
use crate::domain::{Order, OrderStatus, SettlementError};

/// Channels the settlement policy accepts.
const KNOWN_CHANNELS: [&str; 5] = ["web", "store", "partner", "phone", "marketplace"];

/// Checks a single order before it is handed to settlement.
pub fn validate_order(order: &Order) -> Result<(), SettlementError> {
    if order.order_id.trim().is_empty() {
        return Err(SettlementError::NotValidated("missing order id".to_string()));
    }
    if order.subtotal_cents < 0 || order.total_cents < 0 {
        return Err(SettlementError::NegativeAmount {
            order_id: order.order_id.clone(),
        });
    }
    if !channel_is_known(&order.channel) {
        return Err(SettlementError::UnknownChannel(order.channel.clone()));
    }
    if order.fraud_score.is_nan() {
        return Err(SettlementError::NotValidated(order.order_id.clone()));
    }
    Ok(())
}

/// Validates a batch and returns the drafts that survived the quote check.
///
/// The settle-one dry run gives the caller the projected payout of an order
/// without touching the stored order.
pub fn validate_batch(orders: &[Order]) -> Result<Vec<Order>, SettlementError> {
    if orders.is_empty() {
        return Err(SettlementError::EmptyBatch);
    }

    let mut accepted: Vec<Order> = Vec::with_capacity(orders.len());
    for order in orders {
        validate_order(order)?;
        if order.status == OrderStatus::Rejected {
            continue;
        }
        let quote = settle_one(order)?;
        if quote.total_cents > 0 {
            accepted.push(order.clone());
        }
    }

    if accepted.is_empty() {
        return Err(SettlementError::EmptyBatch);
    }
    Ok(accepted)
}

/// Whether the order channel is one the policy knows about.
fn channel_is_known(channel: &str) -> bool {
    let name = channel.trim().to_lowercase();
    if name.is_empty() {
        return true;
    }
    KNOWN_CHANNELS.contains(&name.as_str())
}
