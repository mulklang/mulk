// std/robot/realtime_rt.h
// @mulk-wcet-ns: 2000
// Zero-heap PREEMPT_RT deterministic memory locking, SCHED_FIFO scheduling, and CPU core pinning
#ifndef MULK_ROBOT_REALTIME_RT_H
#define MULK_ROBOT_REALTIME_RT_H

#if defined(__linux__)
#ifndef _GNU_SOURCE
#define _GNU_SOURCE 1
#endif
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif
#endif

#include <errno.h>
#include <stddef.h>
#include <stdint.h>

#if defined(_WIN32)
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <windows.h>
static uint8_t mulk_rt_win_lock_buf[65536];
#elif defined(__linux__) || defined(__APPLE__)
#include <pthread.h>
#include <sched.h>
#include <sys/mman.h>
#if defined(__APPLE__)
#include <mach/mach.h>
#include <mach/mach_time.h>
#include <mach/thread_policy.h>
#endif
#endif

#if defined(__GNUC__) || defined(__clang__)
#define MULK_RT_CTRL_UNUSED __attribute__((unused))
#else
#define MULK_RT_CTRL_UNUSED
#endif

#ifndef ENOTSUP
#if defined(EOPNOTSUPP)
#define MULK_RT_ENOTSUP EOPNOTSUPP
#elif defined(__APPLE__)
#define MULK_RT_ENOTSUP 45
#else
#define MULK_RT_ENOTSUP 95
#endif
#else
#define MULK_RT_ENOTSUP ENOTSUP
#endif

MULK_RT_CTRL_UNUSED static inline void mulk_rt_prefault_stack(void) {
    volatile uint8_t guard[4096];
    for (size_t i = 0u; i < sizeof(guard); i += 64u) {
        guard[i] = 0u;
    }
    (void)guard[0];
}

/* Lock process pages into RAM (Linux mlockall; Windows WorkingSet+VirtualLock; macOS -ENOTSUP). */
MULK_RT_CTRL_UNUSED static inline int64_t mulk_rt_lock_memory(void) {
    mulk_rt_prefault_stack();
#if defined(__linux__)
    if (mlockall(MCL_CURRENT | MCL_FUTURE) == 0) {
        return 0;
    }
    return errno > 0 ? -(int64_t)errno : -1;
#elif defined(__APPLE__)
    return -(int64_t)MULK_RT_ENOTSUP;
#elif defined(_WIN32)
    mulk_rt_win_lock_buf[0] = 0u;
    if (!SetProcessWorkingSetSize(GetCurrentProcess(), (SIZE_T)(16u * 1024u * 1024u), (SIZE_T)(64u * 1024u * 1024u))) {
        return -(int64_t)MULK_RT_ENOTSUP;
    }
    if (!VirtualLock((LPVOID)mulk_rt_win_lock_buf, sizeof(mulk_rt_win_lock_buf))) {
        return -(int64_t)MULK_RT_ENOTSUP;
    }
    return 0;
#else
    return -(int64_t)MULK_RT_ENOTSUP;
#endif
}

/* Release previous locked pages (Linux munlockall; Windows VirtualUnlock; macOS -ENOTSUP). */
MULK_RT_CTRL_UNUSED static inline int64_t mulk_rt_unlock_memory(void) {
#if defined(__linux__)
    if (munlockall() == 0) {
        return 0;
    }
    return errno > 0 ? -(int64_t)errno : -1;
#elif defined(__APPLE__)
    return -(int64_t)MULK_RT_ENOTSUP;
#elif defined(_WIN32)
    return VirtualUnlock((LPVOID)mulk_rt_win_lock_buf, sizeof(mulk_rt_win_lock_buf)) ? 0 : -(int64_t)MULK_RT_ENOTSUP;
#else
    return -(int64_t)MULK_RT_ENOTSUP;
#endif
}

/* Configure deterministic real-time priority (Linux SCHED_FIFO; macOS THREAD_TIME_CONSTRAINT_POLICY; Win32 TIME_CRITICAL). */
MULK_RT_CTRL_UNUSED static inline int64_t mulk_rt_set_fifo_priority(int64_t prio) {
    if (prio <= 0 || prio > 99) return -22; /* -EINVAL */
#if defined(__linux__)
    int min_p = sched_get_priority_min(SCHED_FIFO);
    int max_p = sched_get_priority_max(SCHED_FIFO);
    int clamped = (int)prio;
    if (min_p >= 0 && clamped < min_p) clamped = min_p;
    if (max_p >= 0 && clamped > max_p) clamped = max_p;
    struct sched_param sp;
    sp.sched_priority = clamped;
    int rc = pthread_setschedparam(pthread_self(), SCHED_FIFO, &sp);
    return rc == 0 ? 0 : -(int64_t)rc;
#elif defined(__APPLE__)
    mach_timebase_info_data_t tb = {0, 0};
    mach_timebase_info(&tb);
    if (tb.numer == 0) return -(int64_t)MULK_RT_ENOTSUP;
    uint64_t period_ns = (prio >= 80) ? 500000ULL : ((prio >= 50) ? 1000000ULL : 2000000ULL);
    uint64_t comp_ns = period_ns / 2ULL;
    uint64_t constraint_ns = (period_ns * 9ULL) / 10ULL;
#if defined(__SIZEOF_INT128__)
    uint64_t p_ticks = (uint64_t)((((__uint128_t)period_ns) * tb.denom) / tb.numer);
    uint64_t c_ticks = (uint64_t)((((__uint128_t)comp_ns) * tb.denom) / tb.numer);
    uint64_t l_ticks = (uint64_t)((((__uint128_t)constraint_ns) * tb.denom) / tb.numer);
#else
    uint64_t p_ticks = (period_ns / tb.numer) * tb.denom + ((period_ns % tb.numer) * tb.denom) / tb.numer;
    uint64_t c_ticks = (comp_ns / tb.numer) * tb.denom + ((comp_ns % tb.numer) * tb.denom) / tb.numer;
    uint64_t l_ticks = (constraint_ns / tb.numer) * tb.denom + ((constraint_ns % tb.numer) * tb.denom) / tb.numer;
#endif
    thread_time_constraint_policy_data_t pol;
    pol.period = (uint32_t)(p_ticks > 0ULL ? p_ticks : 1ULL);
    pol.computation = (uint32_t)(c_ticks > 0ULL ? c_ticks : 1ULL);
    pol.constraint = (uint32_t)(l_ticks >= pol.computation ? l_ticks : pol.computation);
    pol.preemptible = TRUE;
    kern_return_t kr = thread_policy_set(
        pthread_mach_thread_np(pthread_self()),
        THREAD_TIME_CONSTRAINT_POLICY,
        (thread_policy_t)&pol,
        THREAD_TIME_CONSTRAINT_POLICY_COUNT
    );
    return (kr == KERN_SUCCESS) ? 0 : -(int64_t)MULK_RT_ENOTSUP;
#elif defined(_WIN32)
    return SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) ? 0 : -(int64_t)MULK_RT_ENOTSUP;
#else
    return -(int64_t)MULK_RT_ENOTSUP;
#endif
}

/* Pin the calling real-time thread to a physical CPU core/affinity tag. Returns 0 or -errno/-ENOTSUP. */
MULK_RT_CTRL_UNUSED static inline int64_t mulk_rt_pin_cpu(int64_t cpu) {
    if (cpu < 0 || cpu >= 64) return -22; /* -EINVAL */
#if defined(__linux__)
    if (cpu >= (int64_t)CPU_SETSIZE) return -22;
    cpu_set_t set;
    CPU_ZERO(&set);
    CPU_SET((int)cpu, &set);
    int rc = pthread_setaffinity_np(pthread_self(), sizeof(set), &set);
    return rc == 0 ? 0 : -(int64_t)rc;
#elif defined(__APPLE__)
#if defined(__arm64__) || defined(__aarch64__)
    (void)cpu;
    return -(int64_t)MULK_RT_ENOTSUP;
#else
    thread_affinity_policy_data_t policy = { .affinity_tag = (integer_t)(cpu + 1) };
    kern_return_t kr = thread_policy_set(
        pthread_mach_thread_np(pthread_self()),
        THREAD_AFFINITY_POLICY,
        (thread_policy_t)&policy,
        THREAD_AFFINITY_POLICY_COUNT
    );
    return (kr == KERN_SUCCESS) ? 0 : -(int64_t)MULK_RT_ENOTSUP;
#endif
#elif defined(_WIN32)
    DWORD_PTR mask = ((DWORD_PTR)1ULL) << (unsigned int)cpu;
    return SetThreadAffinityMask(GetCurrentThread(), mask) != 0 ? 0 : -(int64_t)MULK_RT_ENOTSUP;
#else
    return -(int64_t)MULK_RT_ENOTSUP;
#endif
}

#endif
