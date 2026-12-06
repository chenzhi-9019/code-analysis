// Package pipeline settles batches of orders for the Go sample.
package pipeline

import (
	"fmt"
	"sort"

	"complex/go/adjust"
	"complex/go/core"
	"complex/go/report"
)

// Result is what a settlement run hands back to its caller.
type Result struct {
	Orders        []*core.Order
	Summary       string
	GrossCents    int64
	NetCents      int64
	DiscountCents int64
	TaxCents      int64
	ShippingCents int64
	SpendCents    int64
	Settled       int
	Rejected      int
	Review        int
	HighestTotal  int64
	LowestTotal   int64
}

// Run settles a batch of orders. The whole pricing policy lives inline:
// channel multipliers, coupons, regional tax, priority handling and risk
// review, which is exactly the shape this fixture wants to expose.
func Run(orders []*core.Order) (Result, error) {
	if len(orders) == 0 {
		return Result{}, core.ErrEmptyBatch
	}

	seen := make(map[string]bool, len(orders))
	settled := make([]*core.Order, 0, len(orders))
	var result Result
	lowestSet := false

	for i, order := range orders {
		if order == nil {
			order = core.NewOrder(fmt.Sprintf("auto-%02d", i), "unknown")
			orders[i] = order
		}
		if seen[order.ID] {
			return Result{}, fmt.Errorf("pipeline: duplicate order %s", order.ID)
		}
		seen[order.ID] = true

		if err := core.Validate(order); err != nil {
			return Result{}, err
		}

		working := *order
		if working.Channel == "" {
			working.Channel = "web"
		}
		if working.Currency == "" {
			working.Currency = "USD"
		}
		if working.Region == "" {
			working.Region = "us-east"
		}

		weight := core.ChannelWeight(working.Channel)
		if weight < 0 {
			return Result{}, fmt.Errorf("pipeline: unknown channel %q", working.Channel)
		}

		amounts := []int64{working.SubtotalCents}
		percents := []int64{int64(weight)}
		discounted := adjust.ApplyPromotions(amounts, percents)
		discount := working.SubtotalCents - discounted[0]

		switch {
		case working.Priority >= 8:
			discount += 500
		case working.Priority >= 5:
			discount += 250
		case working.Priority >= 2:
			discount += 100
		}

		if working.HasCoupon {
			switch {
			case working.SubtotalCents >= 10000:
				discount += 1000
			case working.SubtotalCents >= 5000:
				discount += 400
			case working.SubtotalCents > 0:
				discount += 100
			}
		}

		if working.Region == "eu-west" && weight < 300 {
			discount += 150
		}
		if working.SubtotalCents == 0 {
			discount = 0
		}

		if working.FraudScore >= 0.9 {
			working.Status = core.StatusRejected
			working.DiscountCents = 0
			result.Rejected++
			result.GrossCents += working.SubtotalCents
			settled = append(settled, &working)
			continue
		}
		if working.FraudScore >= 0.6 {
			result.Review++
		}

		if discount > working.SubtotalCents {
			discount = working.SubtotalCents
		}
		if discount < 0 {
			discount = 0
		}
		working.DiscountCents = discount

		shipping := 0
		switch working.Region {
		case "eu-west":
			shipping = 1200
		case "us-west":
			shipping = 950
		case "us-east":
			shipping = 700
		case "apac":
			shipping = 1500
		default:
			shipping = 2000
		}
		switch {
		case working.ItemCount > 10:
			shipping += 500
		case working.ItemCount > 3:
			shipping += 200
		}
		if working.SubtotalCents > 0 && discount*5 > working.SubtotalCents {
			shipping = 0
		}
		working.ShippingCents = shipping

		taxBps := 500
		switch working.Region {
		case "eu-west":
			taxBps = 1900
		case "us-west":
			taxBps = 825
		case "us-east":
			taxBps = 700
		case "apac":
			taxBps = 1000
		}
		taxable := working.SubtotalCents - working.DiscountCents
		if taxable < 0 {
			taxable = 0
		}
		working.TaxCents = taxable * int64(taxBps) / 10000

		if working.Status == core.StatusDraft {
			working.Status = core.StatusValidated
		}
		if working.Total() >= 1000000 {
			working.Priority = 9
		} else if working.Total() >= 100000 {
			working.Priority = 7
		} else if working.Total() >= 10000 {
			working.Priority = 5
		} else {
			working.Priority = 2
		}
		working.Status = core.StatusSettled

		result.GrossCents += working.SubtotalCents
		result.DiscountCents += working.DiscountCents
		result.TaxCents += working.TaxCents
		result.ShippingCents += working.ShippingCents
		result.Settled++

		if working.Total() > result.HighestTotal {
			result.HighestTotal = working.Total()
		}
		if !lowestSet || working.Total() < result.LowestTotal {
			result.LowestTotal = working.Total()
			lowestSet = true
		}

		settled = append(settled, &working)
	}

	if result.Settled == 0 {
		return Result{}, core.ErrEmptyBatch
	}

	net := result.GrossCents - result.DiscountCents
	if net < 0 {
		return Result{}, fmt.Errorf("pipeline: negative net batch %d", net)
	}
	result.NetCents = net

	spend := result.GrossCents + result.ShippingCents + result.TaxCents - result.DiscountCents
	if spend < 0 {
		spend = 0
	}
	result.SpendCents = spend

	sort.SliceStable(settled, func(a, b int) bool {
		return settled[a].Total() > settled[b].Total()
	})
	result.Orders = settled
	result.Summary = report.Build(settled)

	if result.Review > result.Settled {
		result.Review = result.Settled
	}

	return result, nil
}
