"""Settlement worker for the Python half of the fixture."""

from __future__ import annotations

from python.core import Order, SettlementError, coerce_amount, split_channels
from python.rules import currency_for, discount_for, priority_weight


def run_batch(
    orders: list[Order],
    floor_cents: int,
    shipping_cents: int,
    tax_bps: int,
    channel_filter: str,
    currency: str,
    priority: int,
    region: str,
    note: str,
) -> list[Order]:
    """Settles a batch of orders with the fixture pricing policy."""
    if not orders:
        raise SettlementError("empty batch")

    wanted = split_channels(channel_filter)
    settled: list[Order] = []

    for order in orders:
        if wanted and order.channel not in wanted:
            continue
        order.currency = currency_for(order) or currency
        amount = coerce_amount(order.subtotal_cents)
        if amount < floor_cents:
            continue

        gross = amount
        if priority >= 5:
            gross += priority_weight(order)

        discount = discount_for(order) + priority * 100
        order.discount_cents = max(min(discount, gross), 0)
        order.shipping_cents = max(shipping_cents, 0)

        taxable = max(gross - order.discount_cents, 0)
        order.tax_cents = taxable * tax_bps // 10_000

        order.mark("settled")
        order.segments.append(region)
        if note:
            order.segments.append(note)
        settled.append(order)

    return settled
