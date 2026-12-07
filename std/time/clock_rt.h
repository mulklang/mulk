// std/time/clock_rt.h
// Zero-heap monotonic & wall-clock C17/POSIX timing primitives for Mulk (`allow: [clock]`)
#ifndef MULK_CLOCK_RT_H
#define MULK_CLOCK_RT_H

#include <stdint.h>
#include <time.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_TIME_UNUSED __attribute__((unused))
#else
#define MULK_TIME_UNUSED
#endif

MULK_TIME_UNUSED static inline int64_t mulk_clock_monotonic_ns(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts) == 0) {
        return (int64_t)ts.tv_sec * 1000000000LL + (int64_t)ts.tv_nsec;
    }
    return 0;
}

MULK_TIME_UNUSED static inline int64_t mulk_clock_unix_ms(void) {
    struct timespec ts;
    if (timespec_get(&ts, TIME_UTC) == TIME_UTC) {
        return (int64_t)ts.tv_sec * 1000LL + (int64_t)(ts.tv_nsec / 1000000LL);
    }
    return 0;
}

MULK_TIME_UNUSED static inline int64_t mulk_clock_sleep_ms(int64_t ms) {
    if (ms <= 0) return 0;
    struct timespec req;
    req.tv_sec = (time_t)(ms / 1000LL);
    req.tv_nsec = (long)((ms % 1000LL) * 1000000LL);
    nanosleep(&req, NULL);
    return ms;
}

#endif // MULK_CLOCK_RT_H
