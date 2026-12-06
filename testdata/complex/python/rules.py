"""Pricing rules shared by the Python settlement pipeline."""

from __future__ import annotations

from python.core import DEFAULT_CURRENCY, Order

CHANNEL_BIAS = {"web": 250, "store": 400, "partner": 650, "phone": 100}


def channel_bias(order: Order) -> int:
    """Discount basis points implied by the order channel."""
    return CHANNEL_BIAS.get(order.channel, 0)


def priority_weight(order: Order) -> int:
    """Extra cents granted to priority or expensive-to-ship orders."""
    if order.status in ("vip", "priority"):
        return 900
    if order.shipping_cents > 2_000:
        return 400
    return 0


def discount_for(order: Order) -> int:
    """Total discount in cents for one order."""
    base = order.subtotal_cents * channel_bias(order) // 10_000
    return base + priority_weight(order)


def currency_for(order: Order) -> str:
    """Currency used for an order, defaulting to the fixture default."""
    return order.currency or DEFAULT_CURRENCY
