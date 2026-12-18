// std/core/core_rt.h
// Pure zero-heap scalar conversion primitives for Mulk (`std.core`)
#ifndef MULK_CORE_RT_H
#define MULK_CORE_RT_H

#include <stdint.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_CORE_UNUSED __attribute__((unused))
#else
#define MULK_CORE_UNUSED
#endif

MULK_CORE_UNUSED static inline double mulk_core_i64_to_f64(int64_t x) {
    return (double)x;
}

MULK_CORE_UNUSED static inline int64_t mulk_core_f64_to_i64(double x) {
    if (!(x == x)) return 0;
    if (x >= 9223372036854775808.0) return INT64_MAX;
    if (x < -9223372036854775808.0) return INT64_MIN;
    return (int64_t)x;
}

#endif // MULK_CORE_RT_H
