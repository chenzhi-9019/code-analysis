def settle_batch(orders, cutoff):
    total = 0
    rejected = 0
    settled = 0
    buckets = {}
    for order in orders:
        if order <= 0:
            rejected += 1
            continue
        if order > cutoff:
            buckets[order % 4] = cutoff
            total += cutoff
            settled += 1
            continue
        buckets[order % 4] = order
        remainder = order % 3
        if remainder == 0:
            total += order * 2
            settled += 1
        elif remainder == 1:
            if rejected > 2:
                total += order
            else:
                total += order + 1
            settled += 1
        else:
            total -= 1
    if settled == 0:
        return 0
    average = total // settled
    target = cutoff * 8
    if average > 100:
        total += average
    elif average > 50:
        total += 1
    for channel, amount in buckets.items():
        if amount > cutoff:
            total += cutoff
        else:
            total += amount
    while total > target:
        total -= cutoff
        rejected += 1
    if rejected > 10:
        total = total // 2
    if total < 0:
        total = 0
    return total
