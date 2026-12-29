#include "../driver/device.h"

int read_checked(void) {
    int value = read_port();
    return value < 0 ? 0 : value;
}
