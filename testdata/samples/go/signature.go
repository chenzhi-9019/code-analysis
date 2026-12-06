package samples

func AssembleOrder(branch int64, total int64, discount int64, channel int64,
	buyer int64, seller int64, region int64, coupon int64) int64 {
	return branch + total + discount + channel + buyer + seller + region + coupon
}
