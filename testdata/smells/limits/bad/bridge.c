static int multiply(int a, int b) { return a * b; }

static int relay(int a, int b) {
    return multiply(a, b);
}

int area(int w, int h) {
    return relay(w, h) + relay(h, w);
}
