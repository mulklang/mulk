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

MULK_ARR_UNUSED static int64_t mulk_arrow_static_i64_col[64];
MULK_ARR_UNUSED static double mulk_arrow_static_f64_col[64];
MULK_ARR_UNUSED static const void* mulk_arrow_static_bufs[2];
MULK_ARR_UNUSED static struct ArrowArray mulk_arrow_static_arr;

MULK_ARR_UNUSED static inline int64_t mulk_arrow_hydrate_sum_i64(int64_t a0, int64_t a1, int64_t a2, int64_t a3) {
    mulk_arrow_static_i64_col[0] = a0;
    mulk_arrow_static_i64_col[1] = a1;
    mulk_arrow_static_i64_col[2] = a2;
    mulk_arrow_static_i64_col[3] = a3;
    mulk_arrow_static_bufs[0] = NULL;
    mulk_arrow_static_bufs[1] = mulk_arrow_static_i64_col;
    mulk_arrow_static_arr.length = 4;
    mulk_arrow_static_arr.null_count = 0;
    mulk_arrow_static_arr.n_buffers = 2;
    mulk_arrow_static_arr.buffers = mulk_arrow_static_bufs;

    const int64_t* view = (const int64_t*)mulk_arrow_static_arr.buffers[1];
    int64_t total = 0;
    for (int64_t i = 0; i < mulk_arrow_static_arr.length; ++i) {
        total += view[i];
    }
    return total;
}

MULK_ARR_UNUSED static inline double mulk_arrow_hydrate_dot_f64(double a0, double a1, double b0, double b1) {
    mulk_arrow_static_f64_col[0] = a0;
    mulk_arrow_static_f64_col[1] = a1;
    mulk_arrow_static_f64_col[2] = b0;
    mulk_arrow_static_f64_col[3] = b1;
    return mulk_arrow_static_f64_col[0] * mulk_arrow_static_f64_col[2]
         + mulk_arrow_static_f64_col[1] * mulk_arrow_static_f64_col[3];
}

#endif
