// std/db/arrow_rt.h
// Zero-Copy Apache Arrow C Data Interface (`ArrowSchema` & `ArrowArray`) Columnar Hydrator
#ifndef MULK_ARROW_RT_H
#define MULK_ARROW_RT_H

#include <stdint.h>
#include <stddef.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_ARR_UNUSED __attribute__((unused))
#else
#define MULK_ARR_UNUSED
#endif

/* Standard Apache Arrow C Data Interface ABI structs */
struct ArrowSchema {
    const char* format;
    const char* name;
    const char* metadata;
    int64_t flags;
    int64_t n_children;
    struct ArrowSchema** children;
    struct ArrowSchema* dictionary;
    void (*release)(struct ArrowSchema*);
    void* private_data;
};

struct ArrowArray {
    int64_t length;
    int64_t null_count;
    int64_t offset;
    int64_t n_buffers;
    int64_t n_children;
    const void** buffers;
    struct ArrowArray** children;
    struct ArrowArray* dictionary;
    void (*release)(struct ArrowArray*);
    void* private_data;
};

MULK_ARR_UNUSED static inline int64_t mulk_arrow_hydrate_sum_i64(int64_t a0, int64_t a1, int64_t a2, int64_t a3) {
    int64_t col[4] = { a0, a1, a2, a3 };
    const void* bufs[2] = { NULL, col };
    struct ArrowArray arr = { 0 };
    arr.length = 4;
    arr.null_count = 0;
    arr.n_buffers = 2;
    arr.buffers = bufs;

    const int64_t* view = (const int64_t*)arr.buffers[1];
    int64_t total = 0;
    for (int64_t i = 0; i < arr.length; ++i) {
        total += view[i];
    }
    return total;
}

MULK_ARR_UNUSED static inline double mulk_arrow_hydrate_dot_f64(double a0, double a1, double b0, double b1) {
    double col[4] = { a0, a1, b0, b1 };
    const void* bufs[2] = { NULL, col };
    struct ArrowArray arr = { 0 };
    arr.length = 4;
    arr.n_buffers = 2;
    arr.buffers = bufs;
    const double* view = (const double*)arr.buffers[1];
    return view[0] * view[2] + view[1] * view[3];
}

#endif
