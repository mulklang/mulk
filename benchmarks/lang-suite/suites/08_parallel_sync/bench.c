#if defined(__linux__)
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L /* clock_gettime, nanosleep under -std=c17 on glibc */
#endif
#endif
#include <pthread.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <time.h>

static uint64_t now_ns(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000000000ULL + (uint64_t)ts.tv_nsec;
}

typedef struct {
    int64_t seed;
    _Atomic int64_t* hits;
    int64_t out;
} WArg;

static void* worker(void* p) {
    WArg* a = (WArg*)p;
    int64_t s = a->seed;
    for (int64_t i = 0; i < 4000000; ++i) {
        s += (i * 17) + 31;
        if ((i & 3) == 0) atomic_fetch_add_explicit(a->hits, 1, memory_order_relaxed);
    }
    a->out = s;
    return NULL;
}

int main(void) {
    _Atomic int64_t hits = 0;
    WArg args[8];
    pthread_t th[8];
    uint64_t t0 = now_ns();
    for (int i = 0; i < 8; ++i) {
        args[i].seed = i + 1;
        args[i].hits = &hits;
        args[i].out = 0;
        pthread_create(&th[i], NULL, worker, &args[i]);
    }
    for (int i = 0; i < 8; ++i) pthread_join(th[i], NULL);
    uint64_t dt = now_ns() - t0;
    int64_t total_hits = atomic_load_explicit(&hits, memory_order_relaxed);
    double ops = (double)total_hits * 1e9 / (double)(dt ? dt : 1);
    printf("BENCH ns=%llu val=%.1f unit=ops/s sum=%lld\n", (unsigned long long)dt, ops, (long long)total_hits);
    return 0;
}
