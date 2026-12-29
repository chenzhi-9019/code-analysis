from dataclasses import dataclass, replace
from datetime import timedelta
from enum import Enum


def seconds_between_days(start_day, end_day):
    return timedelta(days=end_day - start_day).total_seconds()


@dataclass(frozen=True)
class Settings:
    mode: str

    def with_mode(self, value):
        return replace(self, mode=value)


def deliver(item, delivery_policy):
    delivery_policy.apply(item)


def remember(peer, seen=None):
    return [*(seen or []), peer]


def account_key(user):
    return user.billing_account_number()


class Zone(Enum):
    TAXABLE = 42


LOCAL_RATE = 1.17


def bill(row):
    return row["value"] * LOCAL_RATE if row["zone"] == Zone.TAXABLE.value else row["value"]


@dataclass(frozen=True)
class Money:
    cents: int
    currency: str


def transfer(amount: Money, account):
    account.credit(amount)


def cart_size(cart):
    return sum(1 for item in cart.items if not item.expired)


def summarize(readings):
    return sum(r.watts for r in readings if r.valid)


def update_cache(cache, row):
    cache.put(row.id, row)


def normalize(user):
    return {**user, "preferences": {**user["preferences"], "theme": "dark"}}


def settle(values):
    return f"{sum(values)} cents"
