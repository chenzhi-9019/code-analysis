"""Command line entry point for the Python settlement sample."""

from __future__ import annotations

import sys

from python.core import DEFAULT_CURRENCY, Order, describe_order
from python.legacy_report import build_legacy_summary
from python.pipeline import run_batch
from python.report import build_summary, render_rows


def main(argv: list[str]) -> int:
    """Settles a tiny in-memory batch and prints the rendered report."""
    currency = argv[0] if argv else DEFAULT_CURRENCY
    orders = [
        Order(order_id="py-1", customer_id="c-1", channel="web", subtotal_cents=12_000),
        Order(order_id="py-2", customer_id="c-2", channel="partner", subtotal_cents=48_000),
    ]
    settled = run_batch(
        orders,
        1_000,
        900,
        1_900,
        "web,partner",
        currency,
        6,
        "eu-west",
        "cli",
    )
    rows = render_rows(settled, True)
    rows.append(build_legacy_summary(settled))
    request = {
        "path": "out/report.txt",
        "format": "text",
        "page_size": 50,
        "rows": rows,
        "summary": build_summary(settled),
    }
    for row in rows:
        print(row)
    print(f"{request['path']} orders={len(settled)}")
    if settled:
        print(describe_order(settled[-1]))
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
