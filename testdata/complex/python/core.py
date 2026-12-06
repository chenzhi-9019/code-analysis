"""Shared domain vocabulary for the Python half of the complex fixture.

Every other Python module in this directory imports ``core`` for the same
handful of types and helpers, which is what makes it the hub of the sample.
"""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import Iterable

DEFAULT_CURRENCY = "USD"
SETTLED_STATES = ("settled", "captured", "closed")


class SettlementError(Exception):
    """Raised when an order cannot move forward in the pipeline."""


@dataclass
class Order:
    """A customer order as seen by the Python pipeline."""

    order_id: str
    customer_id: str
    channel: str = "web"
    currency: str = DEFAULT_CURRENCY
    status: str = "draft"
    subtotal_cents: int = 0
    discount_cents: int = 0
    shipping_cents: int = 0
    tax_cents: int = 0
    segments: list[str] = field(default_factory=list)

    def total_cents(self) -> int:
        net = max(self.subtotal_cents - self.discount_cents, 0)
        return net + self.shipping_cents + self.tax_cents

    def is_settled(self) -> bool:
        return self.status in SETTLED_STATES

    def mark(self, status: str) -> None:
        self.status = status


def coerce_amount(value: object) -> int:
    """Coerces loosely typed input into a non-negative cents amount."""
    if value is None or isinstance(value, bool):
        return 0
    if isinstance(value, (int, float)):
        return max(int(value), 0)
    if isinstance(value, str):
        text = value.strip().replace(",", "")
        if not text:
            return 0
        return max(int(float(text)), 0)
    raise SettlementError(f"unsupported amount type: {type(value).__name__}")


def split_channels(raw: str) -> list[str]:
    """Splits a comma separated channel list into unique trimmed entries."""
    names: list[str] = []
    for part in raw.split(","):
        name = part.strip().lower()
        if not name or name in names:
            continue
        names.append(name)
    return names


def merge_totals(amounts: Iterable[int]) -> int:
    """Sums a sequence of amounts, ignoring non-positive entries."""
    total = 0
    for amount in amounts:
        if amount <= 0:
            continue
        total += amount
    return total


def describe_order(order: Order) -> str:
    """Renders a compact single line description of an order."""
    return (
        f"{order.order_id}/{order.customer_id} "
        f"channel={order.channel} status={order.status} total={order.total_cents()}"
    )


def _coerce_legacy_channel(channel: object) -> str:
    """Normalises channel codes coming from the retired import jobs."""
    if channel is None:
        return "unknown"
    text = str(channel).strip().lower()
    if not text:
        return "unknown"
    mapping = {"w": "web", "s": "store", "p": "partner", "ph": "phone"}
    return mapping.get(text, text)
