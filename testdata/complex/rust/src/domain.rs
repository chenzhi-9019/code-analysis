//! Shared domain vocabulary for the settlement fixture.
//!
//! The module is imported by `alpha` and `beta`, which is what makes it the
//! shared library module of the Rust subtree.

/// Lifecycle state of a single order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderStatus {
    Draft,
    Validated,
    Settled,
    Rejected,
}

impl Default for OrderStatus {
    fn default() -> Self {
        Self::Draft
    }
}

/// One priced line belonging to an order.
#[derive(Debug, Clone, Default)]
pub struct LineItem {
    pub sku: String,
    pub quantity: u32,
    pub unit_price_cents: i64,
}

impl LineItem {
    /// Price of the line, in cents.
    pub fn total_cents(&self) -> i64 {
        self.unit_price_cents
            .saturating_mul(i64::from(self.quantity))
    }
}

/// Errors surfaced by the settlement stages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettlementError {
    EmptyBatch,
    UnknownChannel(String),
    NegativeAmount { order_id: String },
    DuplicateOrder(String),
    NotValidated(String),
}

/// A customer order plus every attribute the pipeline needs.
///
/// `Order` is deliberately one wide record: it carries pricing, routing, risk
/// and lifecycle state together, which is the shape the fixture wants to
/// expose as an over-grown type.
#[derive(Debug, Clone, Default)]
pub struct Order {
    pub order_id: String,
    pub customer_id: String,
    pub channel: String,
    pub currency: String,
    pub region: String,
    pub status: OrderStatus,
    pub subtotal_cents: i64,
    pub discount_cents: i64,
    pub shipping_cents: i64,
    pub tax_cents: i64,
    pub total_cents: i64,
    pub item_count: u32,
    pub priority: u8,
    pub coupon_code: Option<String>,
    pub fraud_score: f64,
    pub settled_at: Option<String>,
}

impl Order {
    /// Creates a draft order with the mandatory identifiers filled in.
    pub fn new(order_id: &str, customer_id: &str) -> Self {
        let mut order = Order::default();
        order.order_id = order_id.to_string();
        order.customer_id = customer_id.to_string();
        order.currency = "USD".to_string();
        order.region = "us-east".to_string();
        order.priority = 3;
        order
    }

    /// Adds one line item and folds its price into the subtotal.
    pub fn add_item(&mut self, item: &LineItem) {
        self.subtotal_cents = self.subtotal_cents.saturating_add(item.total_cents());
        self.item_count = self.item_count.saturating_add(item.quantity);
    }

    /// Records a discount, never letting it exceed the subtotal.
    pub fn apply_discount(&mut self, cents: i64) {
        let ceiling = self.subtotal_cents.max(0);
        self.discount_cents = cents.clamp(0, ceiling);
        self.recompute_total();
    }

    /// Records the shipping charge for the order.
    pub fn apply_shipping(&mut self, cents: i64) {
        self.shipping_cents = cents.max(0);
        self.recompute_total();
    }

    /// Computes tax from the discounted subtotal using basis points.
    pub fn apply_tax(&mut self, rate_bps: u32) {
        let taxable = (self.subtotal_cents - self.discount_cents).max(0);
        self.tax_cents = taxable.saturating_mul(i64::from(rate_bps)) / 10_000;
        self.recompute_total();
    }

    /// Recomputes the grand total from its parts.
    pub fn recompute_total(&mut self) {
        let net = (self.subtotal_cents - self.discount_cents).max(0);
        self.total_cents = net
            .saturating_add(self.shipping_cents)
            .saturating_add(self.tax_cents);
    }

    /// Moves a draft order to validated, returning whether it changed.
    pub fn mark_validated(&mut self) -> bool {
        if self.status != OrderStatus::Draft {
            return false;
        }
        self.status = OrderStatus::Validated;
        true
    }

    /// Stamps a settled order; rejected orders are left untouched.
    pub fn mark_settled(&mut self, stamp: &str) -> bool {
        if self.status == OrderStatus::Rejected {
            return false;
        }
        self.status = OrderStatus::Settled;
        self.settled_at = Some(stamp.to_string());
        true
    }

    /// Flags orders whose risk score or value puts them in review.
    pub fn is_high_risk(&self) -> bool {
        self.fraud_score >= 0.75 || self.total_cents > 50_000_000
    }

    /// Share of the subtotal that the discount removes.
    pub fn discount_ratio(&self) -> f64 {
        if self.subtotal_cents <= 0 {
            return 0.0;
        }
        self.discount_cents as f64 / self.subtotal_cents as f64
    }

    /// One line human readable description used in logs and reports.
    pub fn describe(&self) -> String {
        format!(
            "{} customer={} channel={} status={:?} total={} {}",
            self.order_id,
            self.customer_id,
            self.channel,
            self.status,
            self.total_cents,
            self.currency
        )
    }
}
