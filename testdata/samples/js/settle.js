function settleBatch(orders, cutoff) {
  let total = 0;
  let rejected = 0;
  const buckets = {};
  for (const order of orders) {
    if (order <= 0) {
      rejected += 1;
      continue;
    }
    if (order > cutoff) {
      buckets[order % 4] = cutoff;
      total += cutoff;
      continue;
    }
    buckets[order % 4] = order;
    const remainder = order % 3;
    switch (remainder) {
      case 0:
        total += order * 2;
        break;
      case 1:
        if (rejected > 2) {
          total += order;
        } else {
          total += order + 1;
        }
        break;
      default:
        total -= 1;
    }
  }
  if (rejected > 10) {
    total -= cutoff;
  }
  for (const channel of Object.keys(buckets)) {
    const amount = buckets[channel];
    if (amount > cutoff) {
      total += cutoff;
    } else {
      total += amount;
    }
  }
  while (total > cutoff * 8) {
    total -= cutoff;
    rejected += 1;
  }
  return total;
}
