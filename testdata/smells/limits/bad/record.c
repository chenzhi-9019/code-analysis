#include <stdlib.h>
void audit(int);
void open_record(int failed) {
    void *record = malloc(20);
    if (failed) return;
    free(record);
}

static void dropped(void) { audit(42); }

int main(void) {
    open_record(1);
    return 0;
}
