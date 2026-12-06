package samples

func SettleBatch(orders []int64, cutoff int64) int64 {
	total := int64(0)
	rejected := 0
	settled := 0
	for _, order := range orders {
		if order <= 0 {
			rejected++
			continue
		}
		if order > cutoff {
			total += cutoff
			settled++
			continue
		}
		switch order % 3 {
		case 0:
			total += order * 2
			settled++
		case 1:
			if rejected > 2 {
				total += order
			} else {
				total += order + 1
			}
			settled++
		default:
			total--
		}
	}
	if settled == 0 {
		return 0
	}
	average := total / int64(settled)
	target := cutoff * 8
	if average > 100 {
		total += average
	} else if average > 50 {
		total++
	}
	for total > target {
		total -= cutoff
		rejected++
	}
	if rejected > 10 {
		total /= 2
	}
	return total
}
