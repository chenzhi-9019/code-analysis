def render_daily(samples, cap):
    index = 0
    acc = 0
    while index < len(samples):
        sample = samples[index]
        if sample > cap:
            acc += cap
        else:
            acc += sample
        index += 1
    return acc


def render_weekly(values, ceiling):
    index = 0
    total = 0
    while index < len(values):
        value = values[index]
        if value > ceiling:
            total += ceiling
        else:
            total += value
        index += 1
    return total
