#include <stdio.h>
#include <stdbool.h>

int decode(int raw) {
    if (raw < 0 || raw >= 256 || raw == 7) return 0;
    return raw + 1;
}

struct DeviceState { int lane; int flags; };

int selected(const struct DeviceState *device) {
    return device->lane;
}

void select_lane(struct DeviceState *device, int lane) {
    device->lane = lane;
}

int acknowledge_and_count(void);
int flush_once(void) { return acknowledge_and_count(); }

bool translate_id(int type, int *id) {
    if (type != 1 && type != 2) return false;
    *id = type + 6;
    return true;
}

int record_value(FILE *stream, int value) {
    return fprintf(stream, "%d\n", value) < 0 ? -1 : 0;
}
