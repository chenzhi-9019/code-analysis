"""Audit helpers that turn orders into rows a reviewer can check."""

from __future__ import annotations

from python.core import Order, describe_order, merge_totals

RISK_THRESHOLD_CENTS = 5_000_000


def audit_rows(orders: list[Order]) -> list[str]:
    """Builds one audit row per order, in input order."""
    rows: list[str] = []
    for order in orders:
        rows.append(describe_order(order))
    return rows


def risky_orders(orders: list[Order]) -> list[Order]:
    """Selects the orders above the review threshold."""
    return [order for order in orders if order.total_cents() > RISK_THRESHOLD_CENTS]


def audit_signature(orders: list[Order]) -> str:
    """Stable signature covering ids, statuses and the merged total."""
    parts = [f"{order.order_id}:{order.status}" for order in orders]
    total = merge_totals(order.total_cents() for order in orders)
    return f"{'|'.join(sorted(parts))}#{total}"
