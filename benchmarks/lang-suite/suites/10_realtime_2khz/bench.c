#if defined(__linux__)
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L /* clock_gettime, nanosleep under -std=c17 on glibc */
#endif
#endif
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

static uint64_t now_ns(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000000000ULL + (uint64_t)ts.tv_nsec;
}

static void sleep_until_ns(uint64_t deadline) {
    uint64_t now = now_ns();
    if (deadline <= now) return;
    uint64_t d = deadline - now;
    struct timespec req = { (time_t)(d / 1000000000ULL), (long)(d % 1000000000ULL) };
    nanosleep(&req, NULL);
}

static int cmp_i64(const void* a, const void* b) {
    int64_t va = *(const int64_t*)a, vb = *(const int64_t*)b;
    return (va > vb) - (va < vb);
}

int main(void) {
    const int N = 400;
    const uint64_t period = 500000ULL;
    int64_t jit[400];
    uint64_t t0 = now_ns();
    uint64_t next = t0 + period;
    for (int i = 0; i < N; ++i) {
        sleep_until_ns(next);
        uint64_t actual = now_ns();
        int64_t diff = (int64_t)actual - (int64_t)next;
        jit[i] = diff < 0 ? -diff : diff;
        next += period;
    }
    uint64_t dt = now_ns() - t0;
    qsort(jit, N, sizeof(int64_t), cmp_i64);
    double p99_us = (double)jit[(int)((N - 1) * 0.99)] / 1000.0;
    printf("BENCH ns=%llu val=%.1f unit=p99_us sum=%d\n", (unsigned long long)dt, p99_us, N);
    return 0;
}
