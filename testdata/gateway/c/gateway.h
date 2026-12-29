#ifndef GATEWAY_H
#define GATEWAY_H
#include <stdbool.h>

enum { BACKUP = 10, CLIENTS = 26 };
typedef struct {
    int credit[BACKUP + 1];
    int receipt[CLIENTS];
} State;
typedef struct {
    State current;
    State previous;
    bool active;
} Gateway;

int decode(char symbol);
char route(State *state, int ticket, int request);
char apply(Gateway *gateway, const char *op);
#endif
