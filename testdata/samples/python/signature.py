def assemble_order(
    branch, total, discount, channel, buyer, seller, region, coupon
):
    return branch + total + discount + channel + buyer + seller + region + coupon
