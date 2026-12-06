long settle_batch(const long *orders, int count, long cutoff) {
    long total = 0;
    long rejected = 0;
    long settled = 0;
    for (int index = 0; index < count; index++) {
        long order = orders[index];
        if (order <= 0) {
            rejected += 1;
            continue;
        }
        if (order > cutoff) {
            total += cutoff;
            settled += 1;
            continue;
        }
        switch (order % 3) {
        case 0:
            total += order * 2;
            settled += 1;
            break;
        case 1:
            if (rejected > 2) {
                total += order;
            } else {
                total += order + 1;
            }
            settled += 1;
            break;
        default:
            total -= 1;
            break;
        }
    }
    if (settled == 0) {
        return 0;
    }
    long average = total / settled;
    if (average > 100) {
        total += average;
    } else if (average > 50) {
        total += 1;
    }
    while (total > cutoff * 8) {
        total -= cutoff;
        rejected += 1;
    }
    return total;
}
