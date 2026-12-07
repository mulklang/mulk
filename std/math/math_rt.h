// std/math/math_rt.h
// Zero-heap standard math primitives for Mulk (`std.math`)
#ifndef MULK_MATH_RT_H
#define MULK_MATH_RT_H

#include <math.h>
#include <stdint.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_MATH_UNUSED __attribute__((unused))
#else
#define MULK_MATH_UNUSED
#endif

MULK_MATH_UNUSED static inline double mulk_math_abs(double x) {
    return fabs(x);
}

MULK_MATH_UNUSED static inline int64_t mulk_math_abs_i64(int64_t x) {
    return x < 0 ? -x : x;
}

MULK_MATH_UNUSED static inline double mulk_math_min(double a, double b) {
    return a < b ? a : b;
}

MULK_MATH_UNUSED static inline double mulk_math_max(double a, double b) {
    return a > b ? a : b;
}

MULK_MATH_UNUSED static inline int64_t mulk_math_min_i64(int64_t a, int64_t b) {
    return a < b ? a : b;
}

MULK_MATH_UNUSED static inline int64_t mulk_math_max_i64(int64_t a, int64_t b) {
    return a > b ? a : b;
}

MULK_MATH_UNUSED static inline double mulk_math_clamp(double x, double lo, double hi) {
    return x < lo ? lo : (x > hi ? hi : x);
}

MULK_MATH_UNUSED static inline int64_t mulk_math_clamp_i64(int64_t x, int64_t lo, int64_t hi) {
    return x < lo ? lo : (x > hi ? hi : x);
}

MULK_MATH_UNUSED static inline double mulk_math_sqrt(double x) {
    return sqrt(x);
}

MULK_MATH_UNUSED static inline double mulk_math_sin(double x) {
    return sin(x);
}

MULK_MATH_UNUSED static inline double mulk_math_cos(double x) {
    return cos(x);
}

MULK_MATH_UNUSED static inline double mulk_math_atan2(double y, double x) {
    return atan2(y, x);
}

MULK_MATH_UNUSED static inline double mulk_math_pow(double base, double ex) {
    return pow(base, ex);
}

MULK_MATH_UNUSED static inline double mulk_math_exp(double x) {
    return exp(x);
}

MULK_MATH_UNUSED static inline double mulk_math_log(double x) {
    return log(x);
}

#endif // MULK_MATH_RT_H
