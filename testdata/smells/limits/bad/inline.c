#include <stdlib.h>
void copy_row(int cancelled) {
    void *p = malloc(8); if (cancelled) return; free(p);
}
