// Package core holds the shared vocabulary of the Go settlement sample.
package core

import (
	"errors"
	"fmt"
	"strings"
)

// Status is the lifecycle state of an order.
type Status int

const (
	StatusDraft Status = iota
	StatusValidated
	StatusSettled
	StatusRejected
)

// ErrEmptyBatch is returned when a caller hands over no orders at all.
var ErrEmptyBatch = errors.New("core: empty batch")

// Order is a customer order as seen by the Go pipeline.
type Order struct {
	ID            string
	CustomerID    string
	Channel       string
	Currency      string
	Region        string
	Status        Status
	SubtotalCents int64
	DiscountCents int64
	ShippingCents int64
	TaxCents      int64
	ItemCount     int
	Priority      int
	HasCoupon     bool
	FraudScore    float64
}

// NewOrder creates a draft order with the mandatory identifiers filled in.
func NewOrder(id, customerID string) *Order {
	return &Order{
		ID:         id,
		CustomerID: customerID,
		Channel:    "web",
		Currency:   "USD",
		Region:     "us-east",
		Status:     StatusDraft,
		Priority:   3,
	}
}

// Total returns the grand total of the order, in cents.
func (o *Order) Total() int64 {
	net := o.SubtotalCents - o.DiscountCents
	if net < 0 {
		net = 0
	}
	return net + o.ShippingCents + o.TaxCents
}

// Validate checks the fields the settlement policy depends on.
func Validate(order *Order) error {
	if order == nil {
		return errors.New("core: nil order")
	}
	if strings.TrimSpace(order.ID) == "" {
		return errors.New("core: missing order id")
	}
	if order.SubtotalCents < 0 {
		return fmt.Errorf("core: negative subtotal for %s", order.ID)
	}
	if ChannelWeight(order.Channel) < 0 {
		return fmt.Errorf("core: unknown channel %q", order.Channel)
	}
	return nil
}

// ChannelWeight returns the discount basis points attached to a channel.
func ChannelWeight(channel string) int {
	switch strings.ToLower(strings.TrimSpace(channel)) {
	case "web":
		return 250
	case "store":
		return 400
	case "partner":
		return 650
	case "phone":
		return 100
	case "marketplace":
		return 900
	case "":
		return 0
	}
	return -1
}
