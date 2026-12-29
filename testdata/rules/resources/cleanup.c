#include <stdlib.h>

void pending(int cancel) {
    char *buf = malloc(16);
    if (cancel) return;
    free(buf);
}

void safe(void) {
    char *packet = malloc(32);
    char *alias = packet;
    free(alias);
}

int sequence(int reset) {
    int counter;
    if (reset) counter = 0;
    return counter;
}

void repeated(void) {
    char *name = malloc(12);
    free(name);
    free(name);
}
