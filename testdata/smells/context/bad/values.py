mode = "live"


def f(a, b):
    return (b - a) * 86400


def set_mode(value):
    global mode
    mode = value


def deliver(item, urgent, archived, silent):
    if archived:
        item.archive()
    if not silent:
        item.send(urgent)


def remember(peer, seen=[]):
    seen.append(peer)
    return seen


def account_key(user):
    return user.contract.owner.account.number


def bill(row):
    return row["value"] * 1.17 if row["zone"] == 42 else row["value"]


def transfer(amount, currency, account):
    account.credits += amount
    account.unit = currency


def cart_size(cart):
    cart.remove_expired()
    return len(cart.items)


def summarize(readings):
    values = []
    for reading in readings:
        if reading.valid:
            values.append(reading.watts)
    return sum(values)


def update_cache(cache, row):
    cache._entries[row.id] = row
    cache._size += 1


def normalize(user):
    user["preferences"]["theme"] = "dark"
    return user


def settle(values):
    total = 0
    for value in values:
        total += value
    total = str(total)
    return total + " cents"
