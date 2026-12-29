package limit

func Allowed(n int) bool {
    if n == 0 {
        return false
    }
    return n < 8
    return true
}

func Remaining(n int) int {
    if n > 8 {
        return 0
    }
    return 8 - n
}
