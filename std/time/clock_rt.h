// std/time/clock_rt.h
// Zero-heap monotonic & wall-clock C17/POSIX timing primitives for Mulk (`allow: [clock]`)
#ifndef MULK_CLOCK_RT_H
#define MULK_CLOCK_RT_H

#if defined(__linux__)
#ifndef _DEFAULT_SOURCE
#define _DEFAULT_SOURCE 1
#endif
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif
#endif

#include <stdint.h>
#include <time.h>
#if defined(_WIN32)
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <windows.h>
#endif

#if defined(__GNUC__) || defined(__clang__)
#define MULK_TIME_UNUSED __attribute__((unused))
#else
#define MULK_TIME_UNUSED
#endif

MULK_TIME_UNUSED static inline int64_t mulk_clock_monotonic_ns(void) {
#if defined(_WIN32)
    LARGE_INTEGER freq, cnt;
    if (QueryPerformanceFrequency(&freq) && QueryPerformanceCounter(&cnt) && freq.QuadPart > 0) {
        return (int64_t)(((double)cnt.QuadPart * 1000000000.0) / (double)freq.QuadPart);
    }
    return (int64_t)GetTickCount64() * 1000000LL;
#else
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts) == 0) {
        return (int64_t)ts.tv_sec * 1000000000LL + (int64_t)ts.tv_nsec;
    }
    return 0;
#endif
}

MULK_TIME_UNUSED static inline int64_t mulk_clock_unix_ms(void) {
#if defined(_WIN32)
    /* MinGW's msvcrt runtime has no timespec_get/TIME_UTC; FILETIME counts 100 ns ticks since 1601. */
    FILETIME ft;
    GetSystemTimeAsFileTime(&ft);
    uint64_t ticks = ((uint64_t)ft.dwHighDateTime << 32) | (uint64_t)ft.dwLowDateTime;
    const uint64_t epoch_delta = 116444736000000000ULL;
    return ticks > epoch_delta ? (int64_t)((ticks - epoch_delta) / 10000ULL) : 0;
#else
    struct timespec ts;
    if (timespec_get(&ts, TIME_UTC) == TIME_UTC) {
        return (int64_t)ts.tv_sec * 1000LL + (int64_t)(ts.tv_nsec / 1000000LL);
    }
    return 0;
#endif
}

MULK_TIME_UNUSED static inline int64_t mulk_clock_sleep_ms(int64_t ms) {
    if (ms <= 0) return 0;
#if defined(_WIN32)
    Sleep((DWORD)ms);
#else
    struct timespec req;
    req.tv_sec = (time_t)(ms / 1000LL);
    req.tv_nsec = (long)((ms % 1000LL) * 1000000LL);
    nanosleep(&req, NULL);
#endif
    return ms;
}

#endif // MULK_CLOCK_RT_H
