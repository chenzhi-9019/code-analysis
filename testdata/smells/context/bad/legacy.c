#include <stdio.h>

int decode(int raw) {
    int ret = 0;
    if (raw >= 0) {
        if (raw < 256) {
            if (raw != 7) {
                ret = raw + 1;
            }
        }
    }
    return ret;
}

struct DeviceState {
    int lane;
    int flags;
};
static struct DeviceState active;

int selected(void) {
    return active.lane;
}

void select_lane(int lane) {
    active.lane = lane;
}

int pending_count(void);
void acknowledge_all(void);

int flush_once(void) {
    if (pending_count() != 0) acknowledge_all();
    return pending_count();
}

int translate_id(int type) {
    if (type == 1) return 7;
    if (type == 2) return 8;
    return -999;
}

int record_value(FILE *stream, int value) {
    fprintf(stream, "%d\n", value);
    return 0;
}
