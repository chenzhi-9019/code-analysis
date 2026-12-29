static int encode(int major, int minor) { return major * 100 + minor; }

static int from_legacy(int minor, int major) {
    return encode(major, minor);
}

int version(void) {
    return from_legacy(2, 4);
}
