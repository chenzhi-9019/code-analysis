static int reserved_renewal(int minutes) {
    int grace = minutes / 3;
    return minutes + grace;
}

static int expiry(int start, int duration) {
    return start + duration;
}

int main(void) {
    return expiry(0, 5);
}
