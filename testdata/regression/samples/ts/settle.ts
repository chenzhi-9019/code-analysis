function settleBatch(orders: number[], cutoff: number): number {
  let total = 0;
  let rejected = 0;
  let index = 0;
  const caps: number[] = [cutoff, cutoff * 2, cutoff * 3];
  const weights: Record<string, number> = { online: 2, retail: 1 };
  do {
    const order = orders[index];
    index += 1;
    if (order <= 0) {
      rejected += 1;
      continue;
    }
    let remaining = order;
    for (const cap of caps) {
      if (remaining > cap) {
        total += cap;
        remaining -= cap;
      } else {
        total += remaining;
        remaining = 0;
      }
    }
    if (remaining > 0) {
      rejected += 1;
    }
  } while (index < orders.length);
  if (index === 0) {
    return 0;
  }
  const average = total / index;
  if (average > 100) {
    total += average;
  } else if (average > 50) {
    total += 1;
  }
  for (const [channel, weight] of Object.entries(weights)) {
    if (weight > 1) {
      total += weight * cutoff;
    } else {
      total += channel.length;
    }
  }
  if (rejected > 10) {
    total -= cutoff;
  }
  return total;
}
