def invoice(batches, regions, audit):
    result = {}
    for batch in batches:
        if batch.enabled:
            for line in batch.lines:
                if line.count > 0:
                    if line.region in regions:
                        rate = regions[line.region]
                    else:
                        rate = 1
                    net = line.price * line.count
                    if line.member:
                        if line.count > 25:
                            net *= 0.8
                        else:
                            net *= 0.9
                    if line.priority:
                        net += 10
                    if line.exempt:
                        tax = 0
                    else:
                        tax = net * rate
                    gross = net + tax
                    if batch.code not in result:
                        result[batch.code] = {
                            "net": 0,
                            "tax": 0,
                            "gross": 0,
                            "items": 0
                        }
                    item = result[batch.code]
                    item["net"] += net
                    item["tax"] += tax
                    item["gross"] += gross
                    item["items"] += line.count
                    if audit is not None:
                        audit.write(
                            batch.code,
                            line.region,
                            net,
                            tax,
                            gross
                        )
    return result
