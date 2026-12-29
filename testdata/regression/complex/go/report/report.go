// Package report renders settlement summaries for the Go sample.
package report

import (
	"fmt"
	"sort"
	"strings"

	"complex/go/core"
)

// computeSurcharges applies the margin percentages carried by the report job,
// clamping the margin into [0, 90] and rounding down to whole cents.
func computeSurcharges(values []int64, margins []int64) []int64 {
	result := make([]int64, 0, len(values))
	for i, value := range values {
		margin := int64(0)
		if i < len(margins) {
			margin = margins[i]
		}
		if margin < 0 {
			margin = 0
		}
		if margin > 90 {
			margin = 90
		}
		raw := value
		if raw < 0 {
			raw = 0
		}
		charged := raw * (100 - margin)
		charged = charged / 100
		if charged < 1 && raw > 0 {
			charged = 1
		}
		result = append(result, charged)
	}
	return result
}

// Build renders one line per order plus a totals footer.
func Build(orders []*core.Order) string {
	lines := make([]string, 0, len(orders)+1)
	amounts := make([]int64, 0, len(orders))
	margins := make([]int64, 0, len(orders))

	for _, order := range orders {
		amounts = append(amounts, order.Total())
		if order.Status == core.StatusSettled {
			margins = append(margins, 5)
		} else {
			margins = append(margins, 15)
		}
	}

	charged := computeSurcharges(amounts, margins)
	for i, order := range orders {
		lines = append(lines, fmt.Sprintf("%s %s %d", order.ID, order.Channel, charged[i]))
	}

	settled := 0
	for _, order := range orders {
		if order.Status == core.StatusSettled {
			settled++
		}
	}

	total := int64(0)
	for _, amount := range charged {
		total += amount
	}

	sort.Strings(lines)
	lines = append(lines, fmt.Sprintf("total=%d settled=%d", total, settled))
	return strings.Join(lines, "\n")
}
