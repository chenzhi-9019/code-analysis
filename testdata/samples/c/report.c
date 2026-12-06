long render_daily(const long *samples, int count, long cap) {
    long acc = 0;
    int index = 0;
    while (index < count) {
        if (samples[index] > cap) {
            acc += cap;
        } else {
            acc += samples[index];
        }
        index += 1;
    }
    return acc;
}

long render_weekly(const long *values, int size, long ceiling) {
    long total = 0;
    int index = 0;
    while (index < size) {
        if (values[index] > ceiling) {
            total += ceiling;
        } else {
            total += values[index];
        }
        index += 1;
    }
    return total;
}
