// std/robot/shm_ring.h
// @mulk-wcet-ns: 800
// Zero-heap, lock-free SPSC ring buffer with hardware-timestamped sensor frames.
#ifndef MULK_SHM_RING_H
#define MULK_SHM_RING_H

#if defined(__linux__)
#ifndef _DEFAULT_SOURCE
#define _DEFAULT_SOURCE 1
#endif
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif
#endif

#include <stdatomic.h>
#include <stdbool.h>
#include <stdint.h>
#include <time.h>
#if defined(_WIN32)
#include "std/core/win_posix_compat.h"
#else
#include <fcntl.h>
#include <sys/mman.h>
#include <unistd.h>
#endif

enum { MULK_RING_CAP = 64 };

typedef struct {
    uint64_t timestamp_ns;
    uint32_t seq;
    uint32_t frame_id;
    double values[8];
} MulkSensorFrame;

typedef struct {
    _Atomic uint32_t head;
    _Atomic uint32_t tail;
    MulkSensorFrame slots[MULK_RING_CAP];
} MulkSpscRing;

static inline uint64_t mulk_hw_timestamp_ns(void) {
#if defined(__APPLE__)
    return clock_gettime_nsec_np(CLOCK_UPTIME_RAW);
#else
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000000000ULL + (uint64_t)ts.tv_nsec;
#endif
}

static inline void mulk_spsc_init(MulkSpscRing* r) {
    atomic_init(&r->head, 0u);
    atomic_init(&r->tail, 0u);
}

static inline bool mulk_spsc_push(MulkSpscRing* r, const MulkSensorFrame* frame) {
    uint32_t head = atomic_load_explicit(&r->head, memory_order_relaxed);
    uint32_t next = (head + 1u) & (MULK_RING_CAP - 1u);
    uint32_t tail = atomic_load_explicit(&r->tail, memory_order_acquire);
    if (next == tail) {
        return false; /* Full */
    }
    r->slots[head] = *frame;
    atomic_store_explicit(&r->head, next, memory_order_release);
    return true;
}

static inline bool mulk_spsc_pop(MulkSpscRing* r, MulkSensorFrame* out) {
    uint32_t tail = atomic_load_explicit(&r->tail, memory_order_relaxed);
    uint32_t head = atomic_load_explicit(&r->head, memory_order_acquire);
    if (tail == head) {
        return false; /* Empty */
    }
    *out = r->slots[tail];
    atomic_store_explicit(&r->tail, (tail + 1u) & (MULK_RING_CAP - 1u), memory_order_release);
    return true;
}

static inline MulkSpscRing* mulk_shm_ring_open(const char* name, bool create) {
#if defined(_WIN32)
    (void)name;
    (void)create;
    return NULL;
#else
    int flags = create ? (O_CREAT | O_RDWR) : O_RDWR;
    int fd = shm_open(name, flags, 0600);
    if (fd < 0) return NULL;
    if (create && ftruncate(fd, (off_t)sizeof(MulkSpscRing)) != 0) {
        close(fd);
        return NULL;
    }
    void* mem = mmap(NULL, sizeof(MulkSpscRing), PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
    close(fd);
    if (mem == MAP_FAILED) return NULL;
    MulkSpscRing* ring = (MulkSpscRing*)mem;
    if (create) mulk_spsc_init(ring);
    return ring;
#endif
}

static inline double mulk_shm_ring_self_test(double val) {
    static MulkSpscRing local_ring;
    mulk_spsc_init(&local_ring);
    MulkSensorFrame in = {
        .timestamp_ns = mulk_hw_timestamp_ns(),
        .seq = 1u,
        .frame_id = 1u,
        .values = { val, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0 }
    };
    MulkSensorFrame out = {0};
    if (mulk_spsc_push(&local_ring, &in) && mulk_spsc_pop(&local_ring, &out)) {
        return out.values[0];
    }
    return 0.0;
}

#endif // MULK_SHM_RING_H
