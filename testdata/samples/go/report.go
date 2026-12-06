package samples

func RenderDaily(samples []int64, cap int64) int64 {
	acc := int64(0)
	for _, sample := range samples {
		acc += sample
		if sample > cap {
			acc -= sample - cap
		}
	}
	return acc
}

func RenderWeekly(values []int64, ceiling int64) int64 {
	total := int64(0)
	for _, value := range values {
		total += value
		if value > ceiling {
			total -= value - ceiling
		}
	}
	return total
}
