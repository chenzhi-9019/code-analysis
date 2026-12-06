long settle_batch(const long *orders, long count, long cutoff) {
    long total = 0;
    long rejected = 0;
    long settled = 0;
    for (long index = 0; index < count; ++index) {
        auto order = orders[index];
        if (order <= 0) {
            rejected += 1;
            continue;
        }
        auto channel = order % 4;
        for (long step = 0; step < channel; ++step) {
            if (order > cutoff) {
                total += cutoff;
            } else {
                total += order;
            }
        }
        settled += 1;
    }
    if (settled == 0) {
        return 0;
    }
    auto average = total / settled;
    for (long replayed = 0; replayed < count; ++replayed) {
        auto order = orders[replayed];
        if (order % 2 == 0) {
            total += order / 2;
        } else {
            total += 1;
        }
    }
    while (average > 100) {
        average = average / 2;
        rejected += 1;
    }
    if (average > 50) {
        total += average;
    } else if (average > 10) {
        total += 1;
    } else {
        total -= 1;
    }
    if (rejected > 10) {
        total -= cutoff;
    }
    return total;
}
