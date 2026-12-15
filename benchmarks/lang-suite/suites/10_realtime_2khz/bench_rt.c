#if defined(__linux__)
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif
#endif
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#if defined(__APPLE__)
#include <mach/mach.h>
#include <mach/mach_time.h>
#include <pthread.h>
#elif defined(__linux__)
#include <sched.h>
#endif

static uint64_t now_ns(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000000000ULL + (uint64_t)ts.tv_nsec;
}

static void enter_realtime(uint64_t period_ns) {
#if defined(__APPLE__)
    uint64_t comp_ns = (period_ns * 8ULL) / 10ULL;
    uint64_t cons_ns = (period_ns * 9ULL) / 10ULL;
    mach_timebase_info_data_t tb = {0, 0};
    mach_timebase_info(&tb);
    if (tb.numer == 0) return;
    uint64_t p_ticks = (uint64_t)((((__uint128_t)period_ns) * tb.denom) / tb.numer);
    uint64_t c_ticks = (uint64_t)((((__uint128_t)comp_ns) * tb.denom) / tb.numer);
    uint64_t l_ticks = (uint64_t)((((__uint128_t)cons_ns) * tb.denom) / tb.numer);
    thread_time_constraint_policy_data_t pol;
    pol.period = (uint32_t)(p_ticks > 0ULL ? p_ticks : 1ULL);
    pol.computation = (uint32_t)(c_ticks > 0ULL ? c_ticks : 1ULL);
    pol.constraint = (uint32_t)(l_ticks >= pol.computation ? l_ticks : pol.computation);
    pol.preemptible = TRUE;
    (void)thread_policy_set(
        pthread_mach_thread_np(pthread_self()),
        THREAD_TIME_CONSTRAINT_POLICY,
        (thread_policy_t)&pol,
        THREAD_TIME_CONSTRAINT_POLICY_COUNT
    );
#elif defined(__linux__)
    struct sched_param sp = { .sched_priority = 50 };
    (void)sched_setscheduler(0, SCHED_FIFO, &sp);
#else
    (void)period_ns;
#endif
}

static void sleep_until_ns(uint64_t deadline) {
    uint64_t now = now_ns();
    if (deadline <= now) return;
    uint64_t delta = deadline - now;
#if defined(__APPLE__)
    if (delta > 80000ULL) {
        static mach_timebase_info_data_t tb = {0, 0};
        if (tb.denom == 0) mach_timebase_info(&tb);
        uint64_t sleep_ns = delta - 60000ULL;
        uint64_t ticks = (uint64_t)((((__uint128_t)sleep_ns) * tb.denom) / tb.numer);
        mach_wait_until(mach_absolute_time() + ticks);
    }
#elif defined(__linux__)
    if (delta > 150000ULL) {
        uint64_t wake = deadline - 100000ULL;
        struct timespec req = { (time_t)(wake / 1000000000ULL), (long)(wake % 1000000000ULL) };
        while (clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &req, NULL) == EINTR) {}
    }
#else
    struct timespec req = { (time_t)(delta / 1000000000ULL), (long)(delta % 1000000000ULL) };
    nanosleep(&req, NULL);
#endif
    while (now_ns() < deadline) {
#if defined(__aarch64__) || defined(__arm64__)
        __asm__ __volatile__("yield" ::: "memory");
#elif defined(__x86_64__) || defined(__i386__)
        __builtin_ia32_pause();
#endif
    }
}

static int cmp_i64(const void* a, const void* b) {
    int64_t va = *(const int64_t*)a, vb = *(const int64_t*)b;
    return (va > vb) - (va < vb);
}

int main(void) {
    const int N = 400;
    const uint64_t period = 500000ULL;
    int64_t jit[400];
    enter_realtime(period);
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
