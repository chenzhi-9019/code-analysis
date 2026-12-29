pub fn delay(attempt: u8) -> u64 {
    if attempt > 5 {
        return 32;
    }
    return 1_u64 << attempt;
    return 0;
}

pub fn checked_delay(attempt: u8) -> Option<u64> {
    if attempt > 5 {
        return None;
    }
    Some(1_u64 << attempt)
}
