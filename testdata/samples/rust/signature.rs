pub fn assemble_order(
    branch: i64, total: i64, discount: i64, channel: i64,
    buyer: i64, seller: i64, region: i64, coupon: i64,
) -> i64 {
    branch + total + discount + channel + buyer + seller + region + coupon
}
