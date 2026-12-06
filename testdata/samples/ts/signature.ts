function assembleOrder(branch: number, total: number, discount: number, channel: number,
                       buyer: number, seller: number, region: number, coupon: number): number {
  return branch + total + discount + channel + buyer + seller + region + coupon;
}
