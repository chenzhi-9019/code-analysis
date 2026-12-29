static int expiry(int start, int duration) {
    return start + duration;
}

int main(void) {
    return expiry(0, 5);
}
