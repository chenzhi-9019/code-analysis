"""Legacy report renderer kept for the archived export jobs."""

from __future__ import annotations

from python.core import Order, SETTLED_STATES


def build_legacy_summary(orders: list[Order]) -> str:
    # The archived export job still feeds this renderer, so the shape of the
    # string must not change: the downstream loader parses it positionally.
    #
    # Field positions, from left to right:
    #   1. number of orders in the batch
    #   2. number of orders already in a settled state
    #   3. number of orders that still need a review
    #   4. the merged grand total, in cents
    #   5. the literal marker "v1" that selects the loader layout
    #
    # Do not reorder the fields, do not add fields, and do not switch to JSON:
    # the loader is frozen until the last archived export is retired, and it
    # silently shifts columns when the count of fields changes.
    #
    # Kept next to the modern renderer on purpose: the CLI still offers the
    # legacy layout behind a flag.
    settled = 0
    review = 0
    gross = 0
    for order in orders:
        gross += order.total_cents()
        if order.status in SETTLED_STATES:
            settled += 1
        elif order.status == "review":
            review += 1
    # The trailing marker is part of the contract with the archived loader.
    return f"{len(orders)}|{settled}|{review}|{gross}|v1"
