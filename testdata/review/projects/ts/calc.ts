export function compute(p0: number, p1: number, p2: number, p3: number, p4: number, p5: number, p6: number) {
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
