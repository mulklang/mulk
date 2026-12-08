// std/db/pool_rt.h
// Share-Mostly-Nothing Lock-Free C11 Atomic NUMA/CCD Connection Pool & Read-Replica Router
#ifndef MULK_DB_POOL_RT_H
#define MULK_DB_POOL_RT_H

#include <stdatomic.h>
#include <stdint.h>
#include <string.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_POOL_UNUSED __attribute__((unused))
#else
#define MULK_POOL_UNUSED
#endif

#define MULK_DB_POOL_MAX_SLOTS 16

typedef struct {
    atomic_int in_use;
    atomic_int is_replica;
    _Atomic int64_t db_handle;
    _Atomic uint64_t acquires;
} MulkPoolConn;

MULK_POOL_UNUSED static MulkPoolConn mulk_db_pool_slots[MULK_DB_POOL_MAX_SLOTS];
MULK_POOL_UNUSED static atomic_int mulk_db_pool_initialized = 0;
MULK_POOL_UNUSED static atomic_flag mulk_db_pool_init_lock = ATOMIC_FLAG_INIT;

MULK_POOL_UNUSED static inline void mulk_pool_ensure_init(void) {
    if (atomic_load_explicit(&mulk_db_pool_initialized, memory_order_acquire) == 1) return;
    while (atomic_flag_test_and_set_explicit(&mulk_db_pool_init_lock, memory_order_acquire)) {}
    if (atomic_load_explicit(&mulk_db_pool_initialized, memory_order_relaxed) == 0) {
        for (int i = 0; i < MULK_DB_POOL_MAX_SLOTS; ++i) {
            atomic_store_explicit(&mulk_db_pool_slots[i].in_use, 0, memory_order_relaxed);
            atomic_store_explicit(&mulk_db_pool_slots[i].is_replica, 0, memory_order_relaxed);
            atomic_store_explicit(&mulk_db_pool_slots[i].db_handle, -1, memory_order_relaxed);
            atomic_store_explicit(&mulk_db_pool_slots[i].acquires, 0u, memory_order_relaxed);
        }
        atomic_store_explicit(&mulk_db_pool_initialized, 1, memory_order_release);
    }
    atomic_flag_clear_explicit(&mulk_db_pool_init_lock, memory_order_release);
}

MULK_POOL_UNUSED static inline int64_t mulk_pool_register_slot(int64_t db_handle, int64_t is_replica) {
    if (db_handle < 0) return -1;
    mulk_pool_ensure_init();
    for (int i = 0; i < MULK_DB_POOL_MAX_SLOTS; ++i) {
        int64_t empty = -1;
        if (atomic_compare_exchange_strong_explicit(
                &mulk_db_pool_slots[i].db_handle, &empty, db_handle,
                memory_order_acq_rel, memory_order_relaxed)) {
            atomic_store_explicit(&mulk_db_pool_slots[i].is_replica, (int)(is_replica != 0), memory_order_release);
            atomic_store_explicit(&mulk_db_pool_slots[i].acquires, 0u, memory_order_release);
            atomic_store_explicit(&mulk_db_pool_slots[i].in_use, 0, memory_order_release);
            return (int64_t)i;
        }
    }
    return -1;
}

/* Lock-free CAS connection checkout supporting read-replica affinity */
MULK_POOL_UNUSED static inline int64_t mulk_pool_acquire(int64_t prefer_replica) {
    mulk_pool_ensure_init();
    for (int pass = 0; pass < 2; ++pass) {
        for (int i = 0; i < MULK_DB_POOL_MAX_SLOTS; ++i) {
            int64_t dh = atomic_load_explicit(&mulk_db_pool_slots[i].db_handle, memory_order_acquire);
            if (dh < 0) continue;
            if (pass == 0 && prefer_replica &&
                !atomic_load_explicit(&mulk_db_pool_slots[i].is_replica, memory_order_acquire)) {
                continue;
            }
            int expected = 0;
            if (atomic_compare_exchange_strong_explicit(
                    &mulk_db_pool_slots[i].in_use, &expected, 1,
                    memory_order_acq_rel, memory_order_relaxed)) {
                atomic_fetch_add_explicit(&mulk_db_pool_slots[i].acquires, 1u, memory_order_relaxed);
                return atomic_load_explicit(&mulk_db_pool_slots[i].db_handle, memory_order_acquire);
            }
        }
    }
    return -1;
}

MULK_POOL_UNUSED static inline int64_t mulk_pool_release(int64_t db_handle) {
    mulk_pool_ensure_init();
    for (int i = 0; i < MULK_DB_POOL_MAX_SLOTS; ++i) {
        if (atomic_load_explicit(&mulk_db_pool_slots[i].db_handle, memory_order_acquire) == db_handle) {
            atomic_store_explicit(&mulk_db_pool_slots[i].in_use, 0, memory_order_release);
            return 0;
        }
    }
    return -1;
}

#endif
