#include "gateway.h"
#include <stdio.h>
#include <string.h>

int main(void) {
    char line[8192];
    const char *spaces = " \t\r\n";
    while (fgets(line, sizeof line, stdin)) {
        Gateway gw = {0};
        char *reserve = strtok(line, spaces);
        char *channels = strtok(NULL, spaces);
        if (!reserve || strlen(reserve) != 1 || !channels || strlen(channels) != BACKUP) return 2;
        gw.current.credit[BACKUP] = decode(*reserve);
        for (int i = 0; i < BACKUP; ++i) gw.current.credit[i] = decode(channels[i]);
        for (char *op = strtok(NULL, spaces); op; op = strtok(NULL, spaces))
            putchar(apply(&gw, op));
        putchar('\n');
    }
    return ferror(stdin) ? 1 : 0;
}
