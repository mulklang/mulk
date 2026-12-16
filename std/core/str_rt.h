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

MULK_STR_UNUSED static inline unsigned char mulk_ascii_lower(unsigned char c) {
    return (c >= 'A' && c <= 'Z') ? (unsigned char)(c + ('a' - 'A')) : c;
}

MULK_STR_UNUSED static inline bool mulk_str_contains_ci(const char* haystack, const char* needle) {
    if (!haystack || !needle) return false;
    size_t nlen = strlen(needle);
    if (nlen == 0u) return true;
    size_t hlen = strlen(haystack);
    if (nlen > hlen) return false;
    for (size_t i = 0u; i + nlen <= hlen; ++i) {
        size_t j = 0u;
        while (j < nlen && mulk_ascii_lower((unsigned char)haystack[i + j]) == mulk_ascii_lower((unsigned char)needle[j])) {
            ++j;
        }
        if (j == nlen) return true;
    }
    return false;
}

MULK_STR_UNUSED static __thread char mulk_str_cat_buf[8][8192];
MULK_STR_UNUSED static __thread int mulk_str_cat_slot = 0;

MULK_STR_UNUSED static inline const char* mulk_str_cat(const char* a, const char* b) {
    char* dst = mulk_str_cat_buf[mulk_str_cat_slot & 7];
    mulk_str_cat_slot = (mulk_str_cat_slot + 1) & 7;
    const char* sa = a ? a : "";
    const char* sb = b ? b : "";
    size_t la = strlen(sa);
    size_t lb = strlen(sb);
    if (la >= 8191u) la = 8191u;
    if (lb >= 8191u - la) lb = 8191u - la;
    memcpy(dst, sa, la);
    memcpy(dst + la, sb, lb);
    dst[la + lb] = '\0';
    return dst;
}

MULK_STR_UNUSED static inline const char* mulk_str_prefix(const char* s, int64_t n) {
    char* dst = mulk_str_cat_buf[mulk_str_cat_slot & 7];
    mulk_str_cat_slot = (mulk_str_cat_slot + 1) & 7;
    if (!s || n <= 0) {
        dst[0] = '\0';
        return dst;
    }
    size_t slen = strlen(s);
    size_t take = ((size_t)n < slen) ? (size_t)n : slen;
    if (take >= 8191u) take = 8191u;
    memcpy(dst, s, take);
    dst[take] = '\0';
    return dst;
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
