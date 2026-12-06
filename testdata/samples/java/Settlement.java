public class Settlement {
    public static long settleBatch(long[] orders, long cutoff) {
        long total = 0;
        long rejected = 0;
        long settled = 0;
        for (long order : orders) {
            if (order <= 0) {
                rejected++;
                continue;
            }
            if (order > cutoff) {
                total += cutoff;
                settled++;
                continue;
            }
            long remainder = order % 3;
            if (remainder == 0) {
                total += order * 2;
                settled++;
            } else if (remainder == 1) {
                if (rejected > 2) {
                    total += order;
                } else {
                    total += order + 1;
                }
                settled++;
            } else {
                total -= 1;
            }
        }
        if (settled == 0) {
            return 0;
        }
        long average = total / settled;
        long target = cutoff * 8;
        if (average > 100) {
            total += average;
        } else if (average > 50) {
            total += 1;
        }
        while (total > target) {
            total -= cutoff;
            rejected++;
        }
        if (rejected > 10) {
            total /= 2;
        }
        return total;
    }
}
