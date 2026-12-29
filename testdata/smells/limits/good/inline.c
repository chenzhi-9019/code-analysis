#include <stdlib.h>
void copy_row(int cancelled) {
    if (cancelled) return;
    void *p = malloc(8);
    free(p);
}
