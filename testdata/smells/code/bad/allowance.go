package billing

func Voice(seconds, free, rate int) int {
    if seconds <= free { return 0 }
    units := (seconds - free + 59) / 60
    return units * rate
}

func Video(duration, included, price int) int {
    if duration <= included { return 0 }
    count := (duration - included + 59) / 60
    return count * price
}
