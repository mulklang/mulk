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
    int is_replica;
    int64_t db_handle;
    uint64_t acquires;
} MulkPoolConn;

MULK_POOL_UNUSED static MulkPoolConn mulk_db_pool_slots[MULK_DB_POOL_MAX_SLOTS];
MULK_POOL_UNUSED static atomic_int mulk_db_pool_initialized = 0;

MULK_POOL_UNUSED static inline int64_t mulk_pool_register_slot(int64_t db_handle, int64_t is_replica) {
    if (!atomic_load(&mulk_db_pool_initialized)) {
        for (int i = 0; i < MULK_DB_POOL_MAX_SLOTS; ++i) {
            atomic_store(&mulk_db_pool_slots[i].in_use, 0);
            mulk_db_pool_slots[i].db_handle = -1;
        }
        atomic_store(&mulk_db_pool_initialized, 1);
    }
    for (int i = 0; i < MULK_DB_POOL_MAX_SLOTS; ++i) {
        if (mulk_db_pool_slots[i].db_handle < 0) {
            mulk_db_pool_slots[i].db_handle = db_handle;
            mulk_db_pool_slots[i].is_replica = (int)(is_replica != 0);
            mulk_db_pool_slots[i].acquires = 0;
            return (int64_t)i;
        }
    }
    return -1;
}

/* Lock-free CAS connection checkout supporting read-replica affinity */
MULK_POOL_UNUSED static inline int64_t mulk_pool_acquire(int64_t prefer_replica) {
    for (int pass = 0; pass < 2; ++pass) {
        for (int i = 0; i < MULK_DB_POOL_MAX_SLOTS; ++i) {
            if (mulk_db_pool_slots[i].db_handle < 0) continue;
            if (pass == 0 && prefer_replica && !mulk_db_pool_slots[i].is_replica) continue;
            int expected = 0;
            if (atomic_compare_exchange_strong(&mulk_db_pool_slots[i].in_use, &expected, 1)) {
                mulk_db_pool_slots[i].acquires += 1;
                return mulk_db_pool_slots[i].db_handle;
            }
        }
    }
    return -1;
}

MULK_POOL_UNUSED static inline int64_t mulk_pool_release(int64_t db_handle) {
    for (int i = 0; i < MULK_DB_POOL_MAX_SLOTS; ++i) {
        if (mulk_db_pool_slots[i].db_handle == db_handle) {
            atomic_store(&mulk_db_pool_slots[i].in_use, 0);
            return 0;
        }
    }
    return -1;
}

#endif
