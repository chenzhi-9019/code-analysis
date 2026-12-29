#include "gateway.h"
#include <string.h>

static char control(Gateway *gw, char cmd) {
    if (cmd == 'N') {
        memset(gw->current.receipt, 0, sizeof gw->current.receipt);
    } else if (cmd == '[' && !gw->active) {
        gw->previous = gw->current;
        gw->active = true;
    } else if ((cmd == ']' || cmd == '~') && gw->active) {
        if (cmd == '~') gw->current = gw->previous;
        gw->active = false;
    } else return 'E';
    return 'K';
}

char apply(Gateway *gw, const char *op) {
    size_t length = strlen(op);
    if (length == 1) return control(gw, *op);
    if (length == 3 && op[0] == '=') {
        int lane = op[1] == 'B' ? BACKUP : op[1] - '0';
        int value = decode(op[2]);
        if ((op[1] != 'B' && (lane < 0 || lane >= BACKUP)) || value < -1)
            return 'E';
        gw->current.credit[lane] = value;
        return 'K';
    }
    int ticket = -1;
    if (length == 3 && op[0] >= 'A' && op[0] <= 'Z') {
        ticket = *op++ - 'A';
    } else if (length != 2) return 'E';
    if (op[0] < '0' || op[0] > '9' || op[1] < '0' || op[1] > '9') return 'E';
    return route(&gw->current, ticket, 10 * (op[0] - '0') + op[1] - '0');
}
