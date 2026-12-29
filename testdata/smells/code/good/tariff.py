def amounts(line, regions):
    discount = 1
    if line.member:
        discount = 0.8 if line.count > 25 else 0.9
    net = line.price * line.count * discount + (10 if line.priority else 0)
    tax = 0 if line.exempt else net * regions.get(line.region, 1)
    return net, tax, net + tax


def invoice(batches, regions, audit):
    result = {}
    for batch in batches:
        if not batch.enabled:
            continue
        for line in batch.lines:
            if line.count <= 0:
                continue
            net, tax, gross = amounts(line, regions)
            entry = result.setdefault(batch.code, dict(net=0, tax=0, gross=0, items=0))
            entry["net"] += net
            entry["tax"] += tax
            entry["gross"] += gross
            entry["items"] += line.count
            if audit is not None:
                audit.write(batch.code, line.region, net, tax, gross)
    return result
