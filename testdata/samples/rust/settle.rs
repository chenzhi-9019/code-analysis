pub fn settle_batch(orders: &[i64], cutoff: i64) -> i64 {
    let mut total = 0;
    let mut rejected = 0;
    let mut settled = 0;
    for order in orders {
        if *order <= 0 {
            rejected += 1;
            continue;
        }
        if *order > cutoff {
            total += cutoff;
            settled += 1;
            continue;
        }
        match *order % 3 {
            0 => {
                total += *order * 2;
                settled += 1;
            }
            1 => {
                if rejected > 2 {
                    total += *order;
                } else {
                    total += *order + 1;
                }
                settled += 1;
            }
            _ => {
                total -= 1;
            }
        }
    }
    if settled == 0 {
        return 0;
    }
    let average = total / settled;
    let target = cutoff * 8;
    if average > 100 {
        total += average;
    } else if average > 50 {
        total += 1;
    }
    while total > target {
        total -= cutoff;
        rejected += 1;
    }
    total
}
