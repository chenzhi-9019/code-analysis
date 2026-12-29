#include "gateway.h"

int decode(char symbol) {
    if (symbol >= '0' && symbol <= '9') return symbol - '0';
    if (symbol == 'X') return -1;
    if (symbol == 'F') return 10;
    return -2;
}

char route(State *state, int ticket, int request) {
    if (ticket >= 0 && state->receipt[ticket] != 0)
        return state->receipt[ticket] == request + 1 ? 'D' : 'C';

    int lane = request / 10;
    int units = request % 10 + 1;
    int selected = lane;
    if (state->credit[lane] < units) {
        if (state->credit[BACKUP] < units) {
            if (state->credit[lane] < 0 && state->credit[BACKUP] < 0)
                return 'U';
            return 'Q';
        }
        selected = BACKUP;
    }
    if (ticket >= 0) {
        state->credit[selected] -= units;
        state->receipt[ticket] = request + 1;
    }
    return selected == BACKUP ? 'B' : 'P';
}
