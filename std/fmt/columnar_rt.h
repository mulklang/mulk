// std/fmt/columnar_rt.h
// Zero-Heap Columnar Analytics & ML Model Serialization:
// HuggingFace Safetensors (`[u64 header_len][JSON][F32 weights]`) + Columnar Table / Arrow IPC Streams
#ifndef MULK_FMT_COLUMNAR_RT_H
#define MULK_FMT_COLUMNAR_RT_H

#include "std/fmt/bin_rt.h"
#include "std/fmt/text_rt.h"
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_FMC_UNUSED __attribute__((unused))
#else
#define MULK_FMC_UNUSED
#endif

static inline void mulk_st_put_u32_le(uint8_t* p, uint32_t v) {
    p[0] = (uint8_t)(v & 0xFFu);
    p[1] = (uint8_t)((v >> 8) & 0xFFu);
    p[2] = (uint8_t)((v >> 16) & 0xFFu);
    p[3] = (uint8_t)((v >> 24) & 0xFFu);
}

static inline uint32_t mulk_st_get_u32_le(const uint8_t* p) {
    return (uint32_t)p[0] | ((uint32_t)p[1] << 8) | ((uint32_t)p[2] << 16) | ((uint32_t)p[3] << 24);
}

/* ============================================================================
 * 1. HuggingFace Safetensors F32 Wire Codec (Zero-Heap)
 * ============================================================================ */

MULK_FMC_UNUSED static inline const char* mulk_st_pack_f32_4_hex(
    const char* tensor_name, double w0, double w1, double w2, double w3, int64_t rows, int64_t cols
) {
    char* out = mulk_fmb_next_slot();
    const char* name = (tensor_name && tensor_name[0]) ? tensor_name : "weight";
    char hdr[320];
    int hlen = snprintf(
        hdr, sizeof(hdr),
        "{\"%s\":{\"dtype\":\"F32\",\"shape\":[%lld,%lld],\"data_offsets\":[0,16]}}",
        name, (long long)(rows > 0 ? rows : 1), (long long)(cols > 0 ? cols : 4)
    );
    if (hlen <= 0) return out;
    size_t pad = (8u - ((size_t)hlen % 8u)) % 8u;
    size_t aligned_hlen = (size_t)hlen + pad;

    uint8_t raw[512];
    if (8u + aligned_hlen + 16u > sizeof(raw)) return out;
    mulk_zc_put_u64_le(raw, (uint64_t)aligned_hlen);
    memcpy(raw + 8u, hdr, (size_t)hlen);
    for (size_t i = 0; i < pad; ++i) raw[8u + (size_t)hlen + i] = ' ';

    float vals[4] = { (float)w0, (float)w1, (float)w2, (float)w3 };
    for (int i = 0; i < 4; ++i) {
        uint32_t fbits = 0u;
        memcpy(&fbits, &vals[i], sizeof(fbits));
        mulk_st_put_u32_le(raw + 8u + aligned_hlen + (size_t)i * 4u, fbits);
    }
    mulk_fmb_to_hex(raw, 8u + aligned_hlen + 16u, out, MULK_FMB_BUF);
    return out;
}

MULK_FMC_UNUSED static inline const char* mulk_st_read_header_json_hex(const char* hex) {
    char* out = mulk_fmb_next_slot();
    uint8_t raw[1800];
    size_t n = 0u;
    if (!mulk_fmb_from_hex(hex, raw, sizeof(raw), &n) || n < 8u) return out;
    uint64_t hlen = mulk_zc_get_u64_le(raw);
    if (hlen == 0ull || 8ull + hlen > (uint64_t)n) return out;
    size_t cp = (size_t)hlen < MULK_FMB_BUF - 1u ? (size_t)hlen : MULK_FMB_BUF - 1u;
    memcpy(out, raw + 8u, cp);
    while (cp > 0u && out[cp - 1u] == ' ') cp--;
    out[cp] = '\0';
    return out;
}

MULK_FMC_UNUSED static inline double mulk_st_read_f32_at_hex(const char* hex, int64_t elem_idx) {
    if (elem_idx < 0) return 0.0;
    uint8_t raw[1800];
    size_t n = 0u;
    if (!mulk_fmb_from_hex(hex, raw, sizeof(raw), &n) || n < 8u) return 0.0;
    uint64_t hlen = mulk_zc_get_u64_le(raw);
    size_t data_off = (size_t)(8ull + hlen) + (size_t)elem_idx * 4u;
    if (data_off + 4u > n) return 0.0;
    uint32_t bits = mulk_st_get_u32_le(raw + data_off);
    float f = 0.0f;
    memcpy(&f, &bits, sizeof(f));
    return (double)f;
}

MULK_FMC_UNUSED static inline double mulk_st_dot_f32_hex(
    const char* hex_a, const char* hex_b, int64_t count
) {
    if (count <= 0) return 0.0;
    uint8_t ra[1800], rb[1800];
    size_t na = 0u, nb = 0u;
    if (!mulk_fmb_from_hex(hex_a, ra, sizeof(ra), &na) || na < 8u) return 0.0;
    if (!mulk_fmb_from_hex(hex_b, rb, sizeof(rb), &nb) || nb < 8u) return 0.0;
    size_t oa = (size_t)(8ull + mulk_zc_get_u64_le(ra));
    size_t ob = (size_t)(8ull + mulk_zc_get_u64_le(rb));
    double acc = 0.0;
    for (int64_t i = 0; i < count; ++i) {
        size_t pa = oa + (size_t)i * 4u;
        size_t pb = ob + (size_t)i * 4u;
        if (pa + 4u > na || pb + 4u > nb) break;
        uint32_t ba = mulk_st_get_u32_le(ra + pa);
        uint32_t bb = mulk_st_get_u32_le(rb + pb);
        float fa = 0.0f, fb = 0.0f;
        memcpy(&fa, &ba, sizeof(fa));
        memcpy(&fb, &bb, sizeof(fb));
        acc += (double)fa * (double)fb;
    }
    return acc;
}

/* ============================================================================
 * 2. Zero-Heap Columnar Table & Arrow IPC Stream (`ARROW1`)
 * ============================================================================ */

enum {
    MULK_COL_MAX_TABLES = 4,
    MULK_COL_MAX_ROWS = 64,
    MULK_COL_MAX_COLS = 4
};

typedef struct {
    int open;
    char name[64];
    int64_t ncols;
    int64_t nrows;
    double cols[MULK_COL_MAX_COLS][MULK_COL_MAX_ROWS];
} MulkColTable;

MULK_FMC_UNUSED static MulkColTable mulk_col_tables[MULK_COL_MAX_TABLES];

MULK_FMC_UNUSED static inline int64_t mulk_col_open(const char* name, int64_t ncols) {
    if (ncols <= 0 || ncols > MULK_COL_MAX_COLS) return -1;
    for (int i = 0; i < MULK_COL_MAX_TABLES; ++i) {
        if (!mulk_col_tables[i].open) {
            memset(&mulk_col_tables[i], 0, sizeof(MulkColTable));
            mulk_col_tables[i].open = 1;
            mulk_col_tables[i].ncols = ncols;
            snprintf(mulk_col_tables[i].name, 64, "%s", (name && name[0]) ? name : "batch");
            return (int64_t)i;
        }
    }
    return -1;
}

MULK_FMC_UNUSED static inline int64_t mulk_col_append_csv(int64_t tbl, const char* csv, int64_t has_header) {
    if (tbl < 0 || tbl >= MULK_COL_MAX_TABLES || !mulk_col_tables[tbl].open || !csv) return -1;
    MulkColTable* t = &mulk_col_tables[tbl];
    int64_t data_rows = mulk_csv_row_count(csv, has_header);
    int64_t start_row = has_header ? 1 : 0;
    int64_t added = 0;
    char cell[64];
    for (int64_t r = 0; r < data_rows && t->nrows < MULK_COL_MAX_ROWS; ++r) {
        for (int64_t c = 0; c < t->ncols; ++c) {
            if (mulk_csv_extract_row_cell(csv, start_row + r, c, ',', cell, sizeof(cell)) && cell[0]) {
                t->cols[c][t->nrows] = strtod(cell, NULL);
            } else {
                t->cols[c][t->nrows] = 0.0;
            }
        }
        t->nrows++;
        added++;
    }
    return added;
}

MULK_FMC_UNUSED static inline int64_t mulk_col_row_count(int64_t tbl) {
    if (tbl < 0 || tbl >= MULK_COL_MAX_TABLES || !mulk_col_tables[tbl].open) return -1;
    return mulk_col_tables[tbl].nrows;
}

MULK_FMC_UNUSED static inline double mulk_col_sum_f64(int64_t tbl, int64_t col_idx) {
    if (tbl < 0 || tbl >= MULK_COL_MAX_TABLES || !mulk_col_tables[tbl].open) return 0.0;
    MulkColTable* t = &mulk_col_tables[tbl];
    if (col_idx < 0 || col_idx >= t->ncols) return 0.0;
    double s = 0.0;
    for (int64_t r = 0; r < t->nrows; ++r) s += t->cols[col_idx][r];
    return s;
}

MULK_FMC_UNUSED static inline double mulk_col_dot_f64(int64_t tbl, int64_t col_a, int64_t col_b) {
    if (tbl < 0 || tbl >= MULK_COL_MAX_TABLES || !mulk_col_tables[tbl].open) return 0.0;
    MulkColTable* t = &mulk_col_tables[tbl];
    if (col_a < 0 || col_a >= t->ncols || col_b < 0 || col_b >= t->ncols) return 0.0;
    double acc = 0.0;
    for (int64_t r = 0; r < t->nrows; ++r) acc += t->cols[col_a][r] * t->cols[col_b][r];
    return acc;
}

/* Export Arrow-compatible IPC envelope (`ARROW1\0\0` + u32 ncols + u32 nrows + LE f64 columns) as hex */
MULK_FMC_UNUSED static inline const char* mulk_col_export_arrow_ipc_hex(int64_t tbl) {
    char* out = mulk_fmb_next_slot();
    if (tbl < 0 || tbl >= MULK_COL_MAX_TABLES || !mulk_col_tables[tbl].open) return out;
    const MulkColTable* t = &mulk_col_tables[tbl];
    size_t data_bytes = (size_t)t->ncols * (size_t)t->nrows * 8u;
    uint8_t raw[1800];
    if (16u + data_bytes > sizeof(raw)) return out;
    memcpy(raw, "ARROW1\0\0", 8u);
    mulk_st_put_u32_le(raw + 8, (uint32_t)t->ncols);
    mulk_st_put_u32_le(raw + 12, (uint32_t)t->nrows);
    size_t pos = 16u;
    for (int64_t c = 0; c < t->ncols; ++c) {
        for (int64_t r = 0; r < t->nrows; ++r) {
            uint64_t bits = 0ull;
            memcpy(&bits, &t->cols[c][r], sizeof(bits));
            mulk_zc_put_u64_le(raw + pos, bits);
            pos += 8u;
        }
    }
    mulk_fmb_to_hex(raw, pos, out, MULK_FMB_BUF);
    return out;
}

MULK_FMC_UNUSED static inline int64_t mulk_col_verify_arrow_ipc_hex(const char* hex) {
    uint8_t raw[1800];
    size_t n = 0u;
    if (!mulk_fmb_from_hex(hex, raw, sizeof(raw), &n) || n < 16u) return -1;
    if (memcmp(raw, "ARROW1\0\0", 8u) != 0) return -1;
    uint32_t nc = mulk_st_get_u32_le(raw + 8);
    uint32_t nr = mulk_st_get_u32_le(raw + 12);
    if ((size_t)nc * (size_t)nr * 8u + 16u != n) return -1;
    return (int64_t)nr;
}

MULK_FMC_UNUSED static inline int64_t mulk_col_close(int64_t tbl) {
    if (tbl < 0 || tbl >= MULK_COL_MAX_TABLES || !mulk_col_tables[tbl].open) return -1;
    mulk_col_tables[tbl].open = 0;
    return 0;
}

#endif // MULK_FMT_COLUMNAR_RT_H
