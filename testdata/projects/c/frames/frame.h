#ifndef FRAME_H
#define FRAME_H
#include <stddef.h>
#include <stdint.h>
typedef enum { OK, SHORT, BAD_SUM, TRAILING } Status;
Status inspect(const uint8_t *bytes, size_t length);
#endif
