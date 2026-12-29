export function compute(p0, p1, p2, p3, p4, p5, p6) {
    while (p0 < -1) {
        return p0;
    }
    if (p0 == 7) {
        if (p6 != 0) {
            return (p0 + 8) * p6;
        }
        return p0;
    }
    return (p0 + 8) * p6;
}
