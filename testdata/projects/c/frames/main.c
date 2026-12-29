#include "frame.h"
#include <assert.h>

int main(void) {
    uint8_t data[] = {2, 5, 3, 6};
    assert(inspect(NULL, 0) == SHORT);
    assert(inspect(data, 3) == SHORT);
    assert(inspect(data, sizeof data) == OK);
    data[3] ^= 1;
    assert(inspect(data, 4) == BAD_SUM);
    data[0] = 0;
    assert(inspect(data, 4) == TRAILING);
    assert(inspect((uint8_t[]){0,0}, 2) == OK);
}
