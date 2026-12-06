//! Fixture crate for the cross-language "complex project" sample.
//!
//! The crate models a small order settlement pipeline:
//!
//! * `domain` holds the shared vocabulary and is used by `alpha` and `beta`,
//! * `alpha` settles a batch and asks `beta` to validate every order,
//! * `beta` validates a batch and asks `alpha` for a per-order quote.

pub mod alpha;
pub mod beta;
pub mod domain;

use alpha::{settle_batch, BatchSettlement};
use beta::validate_batch;
use domain::{Order, SettlementError};

/// Validates the sample batch first and settles it afterwards.
pub fn run() -> Result<BatchSettlement, SettlementError> {
    let orders = sample_batch();
    let checked = validate_batch(&orders)?;
    settle_batch(&checked)
}

/// Builds the tiny in-memory batch the sample settles.
fn sample_batch() -> Vec<Order> {
    let mut web = Order::new("rs-1", "cust-1");
    web.channel = "web".to_string();
    web.region = "eu-west".to_string();
    web.subtotal_cents = 24_000;

    let mut partner = Order::new("rs-2", "cust-2");
    partner.channel = "partner".to_string();
    partner.region = "us-east".to_string();
    partner.subtotal_cents = 96_000;
    partner.coupon_code = Some("SPRING".to_string());

    let mut risky = Order::new("rs-3", "cust-3");
    risky.channel = "marketplace".to_string();
    risky.region = "apac".to_string();
    risky.subtotal_cents = 12_000;
    risky.fraud_score = 0.95;

    vec![web, partner, risky]
}
