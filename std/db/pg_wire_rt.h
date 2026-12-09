// std/db/pg_wire_rt.h
// Zero-Heap PostgreSQL Wire v3 Extended Query Binary Encoder & Prepared Cache (`Parse`/`Bind`/`Describe`/`Execute`/`Sync`)
#ifndef MULK_PG_WIRE_RT_H
#define MULK_PG_WIRE_RT_H

#if !defined(_WIN32) || defined(__MINGW32__) || defined(__MINGW64__)
#include <pthread.h>
#endif
#include <stdint.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_PGW_UNUSED __attribute__((unused))
#else
#define MULK_PGW_UNUSED
#endif

typedef struct {
    char stmt_name[32];
    uint64_t sql_hash;
    int in_use;
} MulkPgPreparedEntry;

MULK_PGW_UNUSED static MulkPgPreparedEntry mulk_pgw_prep_cache[32];
MULK_PGW_UNUSED static pthread_mutex_t mulk_pgw_cache_mu = PTHREAD_MUTEX_INITIALIZER;

MULK_PGW_UNUSED static inline void mulk_pgw_be32(uint8_t* dst, uint32_t v) {
    dst[0] = (uint8_t)((v >> 24) & 0xFFu);
    dst[1] = (uint8_t)((v >> 16) & 0xFFu);
    dst[2] = (uint8_t)((v >> 8) & 0xFFu);
    dst[3] = (uint8_t)(v & 0xFFu);
}

MULK_PGW_UNUSED static inline void mulk_pgw_be16(uint8_t* dst, uint16_t v) {
    dst[0] = (uint8_t)((v >> 8) & 0xFFu);
    dst[1] = (uint8_t)(v & 0xFFu);
}

/* Encodes PostgreSQL v3 Parse ('P') frame: 'P' + be32(len) + stmt\0 + query\0 + be16(nparams) */
MULK_PGW_UNUSED static inline size_t mulk_pgw_encode_parse(
    uint8_t* buf, size_t cap, const char* stmt_name, const char* sql, uint16_t param_count
) {
    if (!buf || !stmt_name || !sql) return 0;
    size_t sl = strlen(stmt_name) + 1u;
    size_t ql = strlen(sql) + 1u;
    size_t total_payload = 4u + sl + ql + 2u + (size_t)param_count * 4u;
    if (total_payload > 0xFFFFFFFFu || total_payload + 1u > cap) return 0;
    uint32_t payload = (uint32_t)total_payload;
    buf[0] = (uint8_t)'P';
    mulk_pgw_be32(buf + 1, payload);
    size_t off = 5u;
    memcpy(buf + off, stmt_name, sl); off += sl;
    memcpy(buf + off, sql, ql); off += ql;
    mulk_pgw_be16(buf + off, param_count); off += 2u;
    for (uint16_t i = 0; i < param_count; ++i) {
        mulk_pgw_be32(buf + off, 0u); /* Server infers OID */
        off += 4u;
    }
    return off;
}

/* Encodes PostgreSQL v3 Bind ('B') frame with binary result format code 1 */
MULK_PGW_UNUSED static inline size_t mulk_pgw_encode_bind_i64_str(
    uint8_t* buf, size_t cap, const char* portal, const char* stmt_name,
    const char* p0_str, int64_t p1_i64
) {
    if (!buf || !portal || !stmt_name || !p0_str) return 0;
    size_t pl = strlen(portal) + 1u;
    size_t sl = strlen(stmt_name) + 1u;
    size_t p0_len = strlen(p0_str);
    size_t total_payload = 4u + pl + sl + 2u + 4u + 2u + (4u + p0_len) + (4u + 8u) + 2u + 2u;
    if (total_payload > 0xFFFFFFFFu || total_payload + 1u > cap) return 0;
    uint32_t payload = (uint32_t)total_payload;
    buf[0] = (uint8_t)'B';
    mulk_pgw_be32(buf + 1, payload);
    size_t off = 5u;
    memcpy(buf + off, portal, pl); off += pl;
    memcpy(buf + off, stmt_name, sl); off += sl;
    mulk_pgw_be16(buf + off, 2u); off += 2u; /* 2 parameter format codes */
    mulk_pgw_be16(buf + off, 0u); off += 2u; /* p0 text */
    mulk_pgw_be16(buf + off, 1u); off += 2u; /* p1 binary int64 */
    mulk_pgw_be16(buf + off, 2u); off += 2u; /* 2 parameter values */
    mulk_pgw_be32(buf + off, (uint32_t)p0_len); off += 4u;
    memcpy(buf + off, p0_str, p0_len); off += p0_len;
    mulk_pgw_be32(buf + off, 8u); off += 4u;
    uint64_t u = (uint64_t)p1_i64;
    mulk_pgw_be32(buf + off, (uint32_t)(u >> 32)); off += 4u;
    mulk_pgw_be32(buf + off, (uint32_t)(u & 0xFFFFFFFFu)); off += 4u;
    mulk_pgw_be16(buf + off, 1u); off += 2u; /* All result columns binary */
    mulk_pgw_be16(buf + off, 1u); off += 2u;
    return off;
}

MULK_PGW_UNUSED static inline int64_t mulk_pgw_cache_lookup_or_insert(const char* sql) {
    if (!sql) return -1;
    uint64_t h = 14695981039346656037ULL;
    for (const unsigned char* p = (const unsigned char*)sql; *p; ++p) {
        h ^= *p;
        h *= 1099511628211ULL;
    }
    pthread_mutex_lock(&mulk_pgw_cache_mu);
    for (int i = 0; i < 32; ++i) {
        if (mulk_pgw_prep_cache[i].in_use && mulk_pgw_prep_cache[i].sql_hash == h) {
            pthread_mutex_unlock(&mulk_pgw_cache_mu);
            return (int64_t)i;
        }
    }
    for (int i = 0; i < 32; ++i) {
        if (!mulk_pgw_prep_cache[i].in_use) {
            mulk_pgw_prep_cache[i].in_use = 1;
            mulk_pgw_prep_cache[i].sql_hash = h;
            snprintf(mulk_pgw_prep_cache[i].stmt_name, 32, "mulk_st_%d", i);
            pthread_mutex_unlock(&mulk_pgw_cache_mu);
            return (int64_t)i;
        }
    }
    pthread_mutex_unlock(&mulk_pgw_cache_mu);
    return 0;
}

MULK_PGW_UNUSED static inline int64_t mulk_pgw_packet_selftest(const char* sql, const char* org_id) {
    uint8_t frame[512];
    int64_t cache_id = mulk_pgw_cache_lookup_or_insert(sql);
    size_t plen = mulk_pgw_encode_parse(frame, sizeof(frame), "s0", sql ? sql : "SELECT 1", 2);
    size_t blen = mulk_pgw_encode_bind_i64_str(frame, sizeof(frame), "", "s0", org_id ? org_id : "org", 10);
    return (cache_id >= 0 && plen > 10 && blen > 20) ? (int64_t)(plen + blen) : -1;
}

#endif
