#if defined(__linux__)
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L /* clock_gettime, nanosleep under -std=c17 on glibc */
#endif
#endif
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

static uint64_t now_ns(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000000000ULL + (uint64_t)ts.tv_nsec;
}

typedef struct {
    char id[32];
    char tag[16];
    float v[4];
    float norm;
} VecPt;

static inline int64_t int8_dot4(int64_t a0, int64_t a1, int64_t a2, int64_t a3,
                                int64_t b0, int64_t b1, int64_t b2, int64_t b3) {
    return (int8_t)a0 * (int8_t)b0 + (int8_t)a1 * (int8_t)b1 +
           (int8_t)a2 * (int8_t)b2 + (int8_t)a3 * (int8_t)b3;
}

int main(void) {
    VecPt pts[200];
    for (int i = 0; i < 200; ++i) {
        if (i == 17) {
            strcpy(pts[i].id, "vec_best");
            pts[i].v[0] = 0.99f; pts[i].v[1] = 0.10f; pts[i].v[2] = 0.05f; pts[i].v[3] = 0.0f;
        } else {
            strcpy(pts[i].id, "vec_other");
            pts[i].v[0] = 0.90f - (float)(i % 10) * 0.05f;
            pts[i].v[1] = 0.10f + (float)(i % 7) * 0.08f;
            pts[i].v[2] = 0.05f + (float)(i % 5) * 0.04f;
            pts[i].v[3] = 0.02f;
        }
        strcpy(pts[i].tag, "ai");
        pts[i].norm = sqrtf(pts[i].v[0]*pts[i].v[0] + pts[i].v[1]*pts[i].v[1] + pts[i].v[2]*pts[i].v[2] + pts[i].v[3]*pts[i].v[3]);
    }
    const float qv[4] = {0.99f, 0.10f, 0.05f, 0.0f};
    const float qn = sqrtf(qv[0]*qv[0] + qv[1]*qv[1] + qv[2]*qv[2] + qv[3]*qv[3]);

    uint64_t t0 = now_ns();
    int64_t hits = 0;
    for (int q = 0; q < 850000; ++q) {
        float best_s = -1e9f;
        const char* best_id = "";
        for (int i = 0; i < 200; ++i) {
            if (strcmp(pts[i].tag, "ai") != 0) continue;
            float dot = pts[i].v[0]*qv[0] + pts[i].v[1]*qv[1] + pts[i].v[2]*qv[2] + pts[i].v[3]*qv[3];
            float cos_s = dot / (pts[i].norm * qn);
            if (cos_s > best_s) { best_s = cos_s; best_id = pts[i].id; }
        }
        if (strcmp(best_id, "vec_best") == 0) hits++;
    }
    int64_t dot_acc = 0;
    for (int64_t k = 0; k < 4000000; ++k) {
        int64_t a = (k % 7) - 3;
        int64_t b = (k % 5) - 2;
        dot_acc += int8_dot4(a, 2, b, 1, 3, -1, 4, 2);
    }
    uint64_t dt = now_ns() - t0;
    int64_t total = hits + dot_acc;
    double ops = (double)(850000 + 4000000) * 1e9 / (double)(dt ? dt : 1);
    printf("BENCH ns=%llu val=%.1f unit=ops/s sum=%lld\n", (unsigned long long)dt, ops, (long long)total);
    return 0;
}
