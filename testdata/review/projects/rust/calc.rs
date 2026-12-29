pub fn compute(p0: i32, p1: i32, p2: i32, p3: i32, p4: i32, p5: i32, p6: i32) -> i32 {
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
