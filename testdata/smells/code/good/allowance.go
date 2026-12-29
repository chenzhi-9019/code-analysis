package billing

func Charge(seconds, free, rate int) int {
    if seconds <= free { return 0 }
    units := (seconds - free + 59) / 60
    return units * rate
}
