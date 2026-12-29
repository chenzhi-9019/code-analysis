static int normalize(int value) {
    return value < 0 ? 0 : value;
}

static int pass_through(int value) {
    return normalize(value);
}

static int convert_seconds(int minutes) {
    return normalize(minutes * 60);
}

int duration(int minutes, int extra) {
    return convert_seconds(minutes) + pass_through(extra);
}
