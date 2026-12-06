public class Signature {
    static long assembleOrder(long branch, long total, long discount, long channel,
                              long buyer, long seller, long region, long coupon) {
        return branch + total + discount + channel + buyer + seller + region + coupon;
    }
}
