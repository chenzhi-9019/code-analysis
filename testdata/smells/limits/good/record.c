#include <stdlib.h>

static void dispose(void *record) {
    free(record);
}

void open_record(int failed) {
    void *record = malloc(20);
    if (failed) {
        dispose(record);
        return;
    }
    free(record);
}

int main(void) {
    open_record(1);
    return 0;
}
