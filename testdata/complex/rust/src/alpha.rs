//! Settlement stage of the sample pipeline.
//!
//! `alpha` calls into `beta` for validation while `beta` calls back into
//! `alpha` for the single-order settlement, so the two modules depend on each
//! other.

use crate::beta::validate_order;
use crate::domain::{Order, OrderStatus, SettlementError};

/// Aggregate handed back by [`settle_batch`].
#[derive(Debug, Clone, Default)]
pub struct BatchSettlement {
    pub orders: Vec<Order>,
    pub gross_cents: i64,
    pub discount_cents: i64,
    pub tax_cents: i64,
    pub shipping_cents: i64,
    pub settled_count: u32,
    pub rejected_count: u32,
    pub review_count: u32,
    pub average_cents: i64,
    pub highest_total: i64,
    pub lowest_total: Option<i64>,
}

/// Builds a fully populated order from loose parts.
pub fn build_order_from_parts(
    order_id: &str,
    customer_id: &str,
    channel: &str,
    currency: &str,
    region: &str,
    priority: u8,
    coupon_code: Option<&str>,
    fraud_score: f64,
    shipping_cents: i64,
    tax_rate_bps: u32,
) -> Order {
    let mut order = Order::new(order_id, customer_id);
    order.channel = channel.to_string();
    order.currency = currency.to_string();
    order.region = region.to_string();
    order.priority = priority;
    order.coupon_code = coupon_code.map(|code| code.to_string());
    order.fraud_score = fraud_score;
    order.apply_shipping(shipping_cents);
    order.apply_tax(tax_rate_bps);
    order.apply_discount(0);
    order
}

/// Settles a single order with the channel policy only.
pub fn settle_one(order: &Order) -> Result<Order, SettlementError> {
    if order.status == OrderStatus::Rejected {
        return Err(SettlementError::NotValidated(order.order_id.clone()));
    }
    if order.total_cents < 0 {
        return Err(SettlementError::NegativeAmount {
            order_id: order.order_id.clone(),
        });
    }

    let mut settled = order.clone();
    if settled.channel.trim().is_empty() {
        settled.channel = "web".to_string();
    }
    let bonus = if settled.priority >= 8 { 500 } else { 0 };
    settled.apply_discount(bonus);
    settled.mark_validated();
    settled.mark_settled("2026-12-01T00:00:00Z");
    Ok(settled)
}

/// Settles every order in the batch in a single pass.
///
/// The body deliberately unpacks the whole pricing policy inline: channel
/// multipliers, coupons, regional tax, priority handling and risk review all
/// live here.
pub fn settle_batch(orders: &[Order]) -> Result<BatchSettlement, SettlementError> {
    if orders.is_empty() {
        return Err(SettlementError::EmptyBatch);
    }

    let mut batch = BatchSettlement::default();
    let mut seen_ids: Vec<String> = Vec::with_capacity(orders.len());

    for order in orders {
        if seen_ids.iter().any(|id| id == &order.order_id) {
            return Err(SettlementError::DuplicateOrder(order.order_id.clone()));
        }
        seen_ids.push(order.order_id.clone());

        if order.subtotal_cents < 0 {
            return Err(SettlementError::NegativeAmount {
                order_id: order.order_id.clone(),
            });
        }

        let mut working = order.clone();
        if working.channel.trim().is_empty() {
            working.channel = "web".to_string();
        }
        if working.currency.trim().is_empty() {
            working.currency = "USD".to_string();
        }
        if working.region.trim().is_empty() {
            working.region = "us-east".to_string();
        }

        let channel_bps: i64 = match working.channel.as_str() {
            "web" => 250,
            "store" => 400,
            "partner" => 650,
            "phone" => 100,
            "marketplace" => 900,
            _ => 0,
        };

        let mut discount_cents = working.subtotal_cents * channel_bps / 10_000;

        if working.priority >= 8 {
            discount_cents += 500;
        } else if working.priority >= 5 {
            discount_cents += 250;
        } else if working.priority >= 2 {
            discount_cents += 100;
        }

        if working.coupon_code.is_some() {
            if working.subtotal_cents >= 10_000 {
                discount_cents += 1_000;
            } else if working.subtotal_cents >= 5_000 {
                discount_cents += 400;
            } else if working.subtotal_cents > 0 {
                discount_cents += 100;
            }
        }

        if working.region == "eu-west" && channel_bps < 300 {
            discount_cents += 150;
        }

        if working.subtotal_cents == 0 {
            discount_cents = 0;
        }

        if working.fraud_score >= 0.9 {
            working.status = OrderStatus::Rejected;
            working.recompute_total();
            batch.rejected_count += 1;
            batch.gross_cents += working.subtotal_cents;
            batch.orders.push(working);
            continue;
        }

        if working.fraud_score >= 0.6 {
            batch.review_count += 1;
        }

        working.apply_discount(discount_cents);

        let base_shipping: i64 = match working.region.as_str() {
            "eu-west" => 1_200,
            "us-west" => 950,
            "us-east" => 700,
            "apac" => 1_500,
            _ => 2_000,
        };
        let mut shipping_cents = base_shipping;
        if working.item_count > 10 {
            shipping_cents += 500;
        } else if working.item_count > 3 {
            shipping_cents += 200;
        }
        if working.discount_ratio() > 0.2 {
            shipping_cents = 0;
        }
        working.apply_shipping(shipping_cents);

        let tax_bps: u32 = match working.region.as_str() {
            "eu-west" => 1_900,
            "us-west" => 825,
            "us-east" => 700,
            "apac" => 1_000,
            _ => 500,
        };
        working.apply_tax(tax_bps);

        validate_order(&working)?;

        if !working.mark_validated() {
            batch.rejected_count += 1;
            batch.orders.push(working);
            continue;
        }

        if working.is_high_risk() {
            batch.review_count += 1;
        }

        if working.total_cents >= 1_000_000 {
            working.priority = 9;
        } else if working.total_cents >= 100_000 {
            working.priority = 7;
        } else if working.total_cents >= 10_000 {
            working.priority = 5;
        } else {
            working.priority = 2;
        }

        if !working.mark_settled("2026-12-01T00:00:00Z") {
            batch.rejected_count += 1;
            batch.orders.push(working);
            continue;
        }

        batch.gross_cents += working.subtotal_cents;
        batch.discount_cents += working.discount_cents;
        batch.tax_cents += working.tax_cents;
        batch.shipping_cents += working.shipping_cents;
        batch.settled_count += 1;

        if working.total_cents > batch.highest_total {
            batch.highest_total = working.total_cents;
        }
        batch.lowest_total = Some(match batch.lowest_total {
            Some(current) => current.min(working.total_cents),
            None => working.total_cents,
        });

        batch.orders.push(working);
    }

    if batch.settled_count == 0 {
        return Err(SettlementError::EmptyBatch);
    }

    let net_total = batch.gross_cents - batch.discount_cents;
    if net_total < 0 {
        return Err(SettlementError::NegativeAmount {
            order_id: "batch".to_string(),
        });
    }

    let spend =
        batch.gross_cents + batch.shipping_cents + batch.tax_cents - batch.discount_cents;
    batch.average_cents = spend / i64::from(batch.settled_count.max(1));

    if batch.review_count > batch.settled_count {
        batch.review_count = batch.settled_count;
    }

    Ok(batch)
}
