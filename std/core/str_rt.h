// std/core/str_rt.h
// Zero-heap string inspection & numeric parsing primitives for Mulk (`std.core.str`)
#ifndef MULK_STR_RT_H
#define MULK_STR_RT_H

#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_STR_UNUSED __attribute__((unused))
#else
#define MULK_STR_UNUSED
#endif

MULK_STR_UNUSED static inline int64_t mulk_str_len(const char* s) {
    return s ? (int64_t)strlen(s) : 0;
}

MULK_STR_UNUSED static inline bool mulk_str_eq(const char* a, const char* b) {
    if (!a || !b) return a == b;
    return strcmp(a, b) == 0;
}

MULK_STR_UNUSED static inline bool mulk_str_contains(const char* haystack, const char* needle) {
    if (!haystack || !needle) return false;
    return strstr(haystack, needle) != NULL;
}

MULK_STR_UNUSED static inline bool mulk_str_starts_with(const char* s, const char* prefix) {
    if (!s || !prefix) return false;
    size_t plen = strlen(prefix);
    return strncmp(s, prefix, plen) == 0;
}

MULK_STR_UNUSED static inline int64_t mulk_parse_i64(const char* s, int64_t fallback) {
    if (!s || !*s) return fallback;
    char* endp = NULL;
    long long v = strtoll(s, &endp, 10);
    if (!endp || endp == s || *endp != '\0') return fallback;
    return (int64_t)v;
}

MULK_STR_UNUSED static inline double mulk_parse_f64(const char* s, double fallback) {
    if (!s || !*s) return fallback;
    char* endp = NULL;
    double v = strtod(s, &endp);
    if (!endp || endp == s || *endp != '\0') return fallback;
    return v;
}

#endif // MULK_STR_RT_H
