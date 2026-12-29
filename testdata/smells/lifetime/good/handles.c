#include <stdlib.h>
void consume(void *);
int InitChannel(int);
void *AcquireBuffer(int);
void ReleaseBuffer(void *);
void Enqueue(void *);

void cancel(int interrupted) {
    void *buf = AcquireBuffer(16);
    if (interrupted) {
        ReleaseBuffer(buf);
        return;
    }
    Enqueue(buf);
}

void replace(void) {
    void *first = malloc(32);
    free(first);
    first = malloc(64);
    free(first);
}

void replay(void) {
    void *item = malloc(24);
    void *alias = item;
    consume(alias);
    free(item);
}

void reset(void) {
    void *page = malloc(40);
    free(page);
}

int translate(int found) {
    int offset;
    if (found) offset = 24;
    else offset = -1;
    return offset;
}

int start(int channel) {
    if (InitChannel(channel) != 0) return 0;
    return 1;
}
