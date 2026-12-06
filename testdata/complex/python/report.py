"""Report rendering for the Python half of the fixture."""

from __future__ import annotations

from python.audit import audit_rows, audit_signature, risky_orders
from python.core import Order, describe_order


def build_summary(orders: list[Order]) -> dict[str, object]:
    """Aggregates the batch level numbers used by the CLI report."""
    totals = [order.total_cents() for order in orders]
    settled = [order for order in orders if order.is_settled()]
    return {
        "orders": len(orders),
        "settled": len(settled),
        "gross_cents": sum(totals),
        "peak_cents": max(totals) if totals else 0,
        "signature": audit_signature(orders),
    }


def render_rows(orders: list[Order], include_risky: bool) -> list[str]:
    """Renders the audit rows, optionally tagging the risky orders."""
    risky_ids = {order.order_id for order in risky_orders(orders)}
    rendered: list[str] = []
    for row in audit_rows(orders):
        rendered.append(row)
    if include_risky:
        for order in orders:
            if order.order_id in risky_ids:
                rendered.append(f"REVIEW {describe_order(order)}")
    return rendered
