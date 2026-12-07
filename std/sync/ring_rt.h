// std/sync/ring_rt.h
// Zero-heap C11 _Atomic lock-free SPSC integer ring buffer (`std.sync`)
#ifndef MULK_SYNC_RING_RT_H
#define MULK_SYNC_RING_RT_H

#include <stdatomic.h>
#include <stdbool.h>
#include <stdint.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_RING_UNUSED __attribute__((unused))
#else
#define MULK_RING_UNUSED
#endif

enum { MULK_SYNC_MAX_RINGS = 8, MULK_SYNC_RING_CAP = 256 };

typedef struct {
    bool active;
    uint32_t mask;
    _Atomic uint32_t head;
    _Atomic uint32_t tail;
    int64_t data[MULK_SYNC_RING_CAP];
} MulkIntSpscRing;

static MulkIntSpscRing mulk_sync_rings[MULK_SYNC_MAX_RINGS];

MULK_RING_UNUSED static inline int64_t mulk_sync_ring_open(void) {
    for (int i = 0; i < MULK_SYNC_MAX_RINGS; ++i) {
        if (!mulk_sync_rings[i].active) {
            mulk_sync_rings[i].active = true;
            mulk_sync_rings[i].mask = MULK_SYNC_RING_CAP - 1u;
            atomic_init(&mulk_sync_rings[i].head, 0u);
            atomic_init(&mulk_sync_rings[i].tail, 0u);
            return (int64_t)(i + 1);
        }
    }
    return -1;
}

MULK_RING_UNUSED static inline bool mulk_sync_ring_push(int64_t handle, int64_t val) {
    int idx = (int)handle - 1;
    if (idx < 0 || idx >= MULK_SYNC_MAX_RINGS || !mulk_sync_rings[idx].active) return false;
    MulkIntSpscRing* r = &mulk_sync_rings[idx];
    uint32_t head = atomic_load_explicit(&r->head, memory_order_relaxed);
    uint32_t next = (head + 1u) & r->mask;
    uint32_t tail = atomic_load_explicit(&r->tail, memory_order_acquire);
    if (next == tail) return false;
    r->data[head] = val;
    atomic_store_explicit(&r->head, next, memory_order_release);
    return true;
}

MULK_RING_UNUSED static inline int64_t mulk_sync_ring_pop(int64_t handle, int64_t fallback) {
    int idx = (int)handle - 1;
    if (idx < 0 || idx >= MULK_SYNC_MAX_RINGS || !mulk_sync_rings[idx].active) return fallback;
    MulkIntSpscRing* r = &mulk_sync_rings[idx];
    uint32_t tail = atomic_load_explicit(&r->tail, memory_order_relaxed);
    uint32_t head = atomic_load_explicit(&r->head, memory_order_acquire);
    if (tail == head) return fallback;
    int64_t v = r->data[tail];
    atomic_store_explicit(&r->tail, (tail + 1u) & r->mask, memory_order_release);
    return v;
}

MULK_RING_UNUSED static inline int64_t mulk_sync_ring_len(int64_t handle) {
    int idx = (int)handle - 1;
    if (idx < 0 || idx >= MULK_SYNC_MAX_RINGS || !mulk_sync_rings[idx].active) return 0;
    MulkIntSpscRing* r = &mulk_sync_rings[idx];
    uint32_t h = atomic_load_explicit(&r->head, memory_order_acquire);
    uint32_t t = atomic_load_explicit(&r->tail, memory_order_acquire);
    return (int64_t)((h - t) & r->mask);
}

MULK_RING_UNUSED static inline void mulk_sync_ring_close(int64_t handle) {
    int idx = (int)handle - 1;
    if (idx >= 0 && idx < MULK_SYNC_MAX_RINGS) mulk_sync_rings[idx].active = false;
}

#endif // MULK_SYNC_RING_RT_H
