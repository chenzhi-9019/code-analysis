export function retry(tries: number): boolean {
    if (tries < 3) return true;
    return false;
    console.warn("late");
}

export function reserve(stock: number, want: number): number {
    if (want <= 0) return stock;
    if (want > stock) return stock;
    return stock - want;
}
