#if defined(__linux__)
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L /* clock_gettime, nanosleep under -std=c17 on glibc */
#endif
#endif
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

static uint64_t now_ns(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000000000ULL + (uint64_t)ts.tv_nsec;
}

typedef struct {
    char* data;
    size_t len;
    size_t cap;
} SB;

static inline void sb_grow(SB* b, size_t extra) {
    if (b->len + extra + 1u > b->cap) {
        size_t nc = b->cap ? b->cap * 2u : 32u;
        while (nc < b->len + extra + 1u) nc *= 2u;
        b->data = (char*)realloc(b->data, nc);
        b->cap = nc;
    }
}

static inline void sb_add(SB* b, const char* s, size_t sl) {
    sb_grow(b, sl);
    memcpy(b->data + b->len, s, sl);
    b->len += sl;
    b->data[b->len] = '\0';
}

static inline void sb_add_i64(SB* b, int64_t n) {
    char buf[32];
    size_t i = sizeof(buf);
    uint64_t u = (n < 0) ? (0ULL - (uint64_t)n) : (uint64_t)n;
    do { buf[--i] = (char)('0' + (u % 10ULL)); u /= 10ULL; } while (u > 0ULL);
    if (n < 0) buf[--i] = '-';
    sb_add(b, buf + i, sizeof(buf) - i);
}

int main(void) {
    SB sb = { (char*)malloc(32u), 0, 32u };
    sb.data[0] = '\0';
    uint64_t t0 = now_ns();
    int64_t acc = 0;
    for (int64_t r = 0; r < 1000; ++r) {
        sb.len = 0;
        sb.data[0] = '\0';
        for (int64_t i = 0; i < 10000; ++i) {
            sb_add(&sb, "id=", 3u);
            sb_add_i64(&sb, i);
            sb_add(&sb, ",val=", 5u);
            sb_add_i64(&sb, i * 7 + r);
            sb_add(&sb, "\n", 1u);
        }
        acc += (int64_t)sb.len;
        if (strstr(sb.data, "id=9999,") != NULL) acc += 1;
    }
    uint64_t dt = now_ns() - t0;
    free(sb.data);
    double ops = 10000000.0 * 1e9 / (double)(dt ? dt : 1);
    printf("BENCH ns=%llu val=%.1f unit=rows/s sum=%lld\n", (unsigned long long)dt, ops, (long long)acc);
    return 0;
}
