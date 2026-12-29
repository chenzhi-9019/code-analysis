#include "frame.h"

static uint8_t checksum(const uint8_t *payload, size_t n) {
    uint8_t sum = 0;
    for (size_t i = 0; i < n; ++i) sum ^= payload[i];
    return sum;
}

Status inspect(const uint8_t *bytes, size_t length) {
    if (!bytes || length < 2) return SHORT;
    size_t count = bytes[0];
    if (count > length - 2) return SHORT;
    if (count < length - 2) return TRAILING;
    if (checksum(bytes + 1, count) != bytes[count + 1]) return BAD_SUM;
    return OK;
}
