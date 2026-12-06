long render_daily(const long *samples, long count, long cap) {
    long acc = 0;
    long index = 0;
    while (index < count) {
        auto sample = samples[index];
        acc += sample > cap ? cap : sample;
        ++index;
    }
    return acc;
}

long render_weekly(const long *values, long size, long ceiling) {
    long total = 0;
    long index = 0;
    while (index < size) {
        auto value = values[index];
        total += value > ceiling ? ceiling : value;
        ++index;
    }
    return total;
}
