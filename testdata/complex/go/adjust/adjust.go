// Package adjust applies campaign percentages to batches of line amounts.
package adjust

// ApplyPromotions scales every amount by the matching campaign percentage,
// clamping the percentage into [0, 90] and rounding down to whole cents.
func ApplyPromotions(amounts []int64, percents []int64) []int64 {
	out := make([]int64, 0, len(amounts))
	for i, amount := range amounts {
		pct := int64(0)
		if i < len(percents) {
			pct = percents[i]
		}
		if pct < 0 {
			pct = 0
		}
		if pct > 90 {
			pct = 90
		}
		base := amount
		if base < 0 {
			base = 0
		}
		scaled := base * (100 - pct)
		scaled = scaled / 100
		if scaled < 1 && base > 0 {
			scaled = 1
		}
		out = append(out, scaled)
	}
	return out
}
