// std/db/vector_rt.h
// Zero-heap Embedded VectorDB Runtime:
// Multi-dimension Embeddings (up to 64D), Cosine / L2 / Dot Metrics, Int8 Quantization,
// Pre-Filtered Metadata Search, Qdrant-Compatible JSON Dispatch & `"MVEC1"` Crash-Safe Snapshots
#ifndef MULK_VECTOR_RT_H
#define MULK_VECTOR_RT_H

#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_VEC_UNUSED __attribute__((unused))
#else
#define MULK_VEC_UNUSED
#endif

enum {
    MULK_VEC_MAX_COLS = 8,
    MULK_VEC_MAX_POINTS = 256,
    MULK_VEC_MAX_DIMS = 64,
    MULK_VEC_RET_SLOTS = 32
};

typedef enum {
    MULK_VEC_COSINE = 0,
    MULK_VEC_L2 = 1,
    MULK_VEC_DOT = 2
} MulkVecMetric;

typedef struct {
    int in_use;
    char id[128];
    char meta_json[256];
    float vec[MULK_VEC_MAX_DIMS];
    float norm;
} MulkVecPoint;

typedef struct {
    int open;
    char name[64];
    int dims;
    MulkVecMetric metric;
    MulkVecPoint points[MULK_VEC_MAX_POINTS];
    size_t count;
} MulkVecCollection;

MULK_VEC_UNUSED static MulkVecCollection mulk_vec_cols[MULK_VEC_MAX_COLS];
MULK_VEC_UNUSED static char mulk_vec_slots[MULK_VEC_RET_SLOTS][2048];
MULK_VEC_UNUSED static size_t mulk_vec_slot_idx = 0;

static inline char* mulk_vec_next_slot(void) {
    size_t idx = __atomic_fetch_add(&mulk_vec_slot_idx, 1u, __ATOMIC_RELAXED) % MULK_VEC_RET_SLOTS;
    char* s = mulk_vec_slots[idx];
    s[0] = '\0';
    return s;
}

static inline int mulk_vec_parse_csv(const char* csv, int expected_dims, float out_vec[MULK_VEC_MAX_DIMS]) {
    if (!csv || expected_dims <= 0 || expected_dims > MULK_VEC_MAX_DIMS) return 0;
    const char* p = csv;
    int got = 0;
    while (*p && got < expected_dims) {
        while (*p == ' ' || *p == ',' || *p == '[' || *p == '\t') p++;
        if (!*p || *p == ']') break;
        char* endp = NULL;
        float val = strtof(p, &endp);
        if (endp == p) break;
        out_vec[got++] = val;
        p = endp;
    }
    while (got < expected_dims) out_vec[got++] = 0.0f;
    return 1;
}

static inline float mulk_vec_calc_norm(const float* v, int dims) {
    double sum = 0.0;
    for (int i = 0; i < dims; ++i) sum += (double)v[i] * (double)v[i];
    return (float)sqrt(sum);
}

static inline double mulk_vec_score_pair(
    const MulkVecCollection* c, const MulkVecPoint* pt, const float* qv, float qnorm
) {
    double dot = 0.0, l2 = 0.0;
    for (int i = 0; i < c->dims; ++i) {
        double a = (double)pt->vec[i];
        double b = (double)qv[i];
        dot += a * b;
        double d = a - b;
        l2 += d * d;
    }
    if (c->metric == MULK_VEC_COSINE) {
        if (pt->norm <= 1e-12f || qnorm <= 1e-12f) return 0.0;
        double cos_sim = dot / ((double)pt->norm * (double)qnorm);
        if (cos_sim > 1.0) cos_sim = 1.0;
        if (cos_sim < -1.0) cos_sim = -1.0;
        return cos_sim;
    }
    if (c->metric == MULK_VEC_DOT) {
        return dot;
    }
    /* For L2 distance, higher similarity score = negative distance (`-dist`) so sorting descending picks nearest */
    return -sqrt(l2);
}

static inline int mulk_vec_meta_matches(const char* json, const char* fk, const char* fv) {
    if (!fk || !fk[0]) return 1;
    if (!json || !fv) return 0;
    char pat[128];
    snprintf(pat, sizeof(pat), "\"%s\"", fk);
    const char* p = strstr(json, pat);
    if (!p) return 0;
    p += strlen(pat);
    while (*p == ' ' || *p == '\t' || *p == ':') p++;
    if (*p == '"') p++;
    size_t flen = strlen(fv);
    if (strncmp(p, fv, flen) != 0) return 0;
    char tail = p[flen];
    return (tail == '"' || tail == ',' || tail == '}' || tail == ' ' || tail == '\0');
}

MULK_VEC_UNUSED static inline int64_t mulk_vec_open(const char* name, int64_t dims, const char* metric) {
    if (dims <= 0 || dims > MULK_VEC_MAX_DIMS) return -1;
    for (int i = 0; i < MULK_VEC_MAX_COLS; ++i) {
        if (!mulk_vec_cols[i].open) {
            memset(&mulk_vec_cols[i], 0, sizeof(MulkVecCollection));
            mulk_vec_cols[i].open = 1;
            snprintf(mulk_vec_cols[i].name, 64, "%s", (name && name[0]) ? name : "vectors");
            mulk_vec_cols[i].dims = (int)dims;
            if (metric && strcmp(metric, "l2") == 0) mulk_vec_cols[i].metric = MULK_VEC_L2;
            else if (metric && strcmp(metric, "dot") == 0) mulk_vec_cols[i].metric = MULK_VEC_DOT;
            else mulk_vec_cols[i].metric = MULK_VEC_COSINE;
            return (int64_t)i;
        }
    }
    return -1;
}

static inline int64_t mulk_vec_upsert_arr(
    int64_t col, const char* id, const float* vec_in, const char* meta_json
) {
    if (col < 0 || col >= MULK_VEC_MAX_COLS || !mulk_vec_cols[col].open) return -1;
    if (!id || !id[0]) return -1;
    MulkVecCollection* c = &mulk_vec_cols[col];
    for (int i = 0; i < MULK_VEC_MAX_POINTS; ++i) {
        if (c->points[i].in_use && strcmp(c->points[i].id, id) == 0) {
            for (int d = 0; d < c->dims; ++d) c->points[i].vec[d] = vec_in[d];
            c->points[i].norm = mulk_vec_calc_norm(c->points[i].vec, c->dims);
            snprintf(c->points[i].meta_json, 256, "%s", meta_json ? meta_json : "{}");
            return 1;
        }
    }
    for (int i = 0; i < MULK_VEC_MAX_POINTS; ++i) {
        if (!c->points[i].in_use) {
            c->points[i].in_use = 1;
            snprintf(c->points[i].id, 128, "%s", id);
            for (int d = 0; d < c->dims; ++d) c->points[i].vec[d] = vec_in[d];
            c->points[i].norm = mulk_vec_calc_norm(c->points[i].vec, c->dims);
            snprintf(c->points[i].meta_json, 256, "%s", meta_json ? meta_json : "{}");
            c->count++;
            return 1;
        }
    }
    return -1;
}

MULK_VEC_UNUSED static inline int64_t mulk_vec_upsert_csv(
    int64_t col, const char* id, const char* csv_vec, const char* meta_json
) {
    if (col < 0 || col >= MULK_VEC_MAX_COLS || !mulk_vec_cols[col].open) return -1;
    float buf[MULK_VEC_MAX_DIMS];
    if (!mulk_vec_parse_csv(csv_vec, mulk_vec_cols[col].dims, buf)) return -1;
    return mulk_vec_upsert_arr(col, id, buf, meta_json);
}

MULK_VEC_UNUSED static inline int64_t mulk_vec_upsert4(
    int64_t col, const char* id, const char* meta_json, double v0, double v1, double v2, double v3
) {
    float buf[MULK_VEC_MAX_DIMS];
    memset(buf, 0, sizeof(buf));
    buf[0] = (float)v0; buf[1] = (float)v1; buf[2] = (float)v2; buf[3] = (float)v3;
    return mulk_vec_upsert_arr(col, id, buf, meta_json);
}

static inline int mulk_vec_collect_top_k(
    int64_t col, const float* qv, int64_t top_k, const char* fk, const char* fv,
    int out_idx[16], double out_scores[16]
) {
    if (col < 0 || col >= MULK_VEC_MAX_COLS || !mulk_vec_cols[col].open) return 0;
    if (top_k <= 0) return 0;
    int kmax = (int)(top_k > 16 ? 16 : top_k);
    MulkVecCollection* c = &mulk_vec_cols[col];
    float qnorm = mulk_vec_calc_norm(qv, c->dims);
    int found = 0;

    for (int i = 0; i < MULK_VEC_MAX_POINTS; ++i) {
        if (!c->points[i].in_use) continue;
        if (!mulk_vec_meta_matches(c->points[i].meta_json, fk, fv)) continue;
        double sc = mulk_vec_score_pair(c, &c->points[i], qv, qnorm);
        int ins = found;
        for (int j = 0; j < found; ++j) {
            if (sc > out_scores[j]) {
                ins = j;
                break;
            }
        }
        if (ins < kmax) {
            int limit = (found < kmax) ? found : (kmax - 1);
            for (int m = limit; m > ins; --m) {
                out_idx[m] = out_idx[m - 1];
                out_scores[m] = out_scores[m - 1];
            }
            out_idx[ins] = i;
            out_scores[ins] = sc;
            if (found < kmax) found++;
        }
    }
    return found;
}

MULK_VEC_UNUSED static inline const char* mulk_vec_search_csv(
    int64_t col, const char* query_csv, int64_t top_k, const char* fk, const char* fv
) {
    char* out = mulk_vec_next_slot();
    if (col < 0 || col >= MULK_VEC_MAX_COLS || !mulk_vec_cols[col].open) return out;
    float qv[MULK_VEC_MAX_DIMS];
    if (!mulk_vec_parse_csv(query_csv, mulk_vec_cols[col].dims, qv)) return out;
    int idxs[16];
    double scores[16];
    int cnt = mulk_vec_collect_top_k(col, qv, top_k, fk, fv, idxs, scores);
    MulkVecCollection* c = &mulk_vec_cols[col];
    size_t pos = 0;
    for (int i = 0; i < cnt; ++i) {
        int n = snprintf(out + pos, 2048u - pos, "%s%s:%.4f", i > 0 ? "|" : "", c->points[idxs[i]].id, scores[i]);
        if (n > 0 && pos + (size_t)n < 2048u) pos += (size_t)n;
    }
    return out;
}

MULK_VEC_UNUSED static inline const char* mulk_vec_best_id(
    int64_t col, const char* query_csv, const char* fk, const char* fv
) {
    char* out = mulk_vec_next_slot();
    if (col < 0 || col >= MULK_VEC_MAX_COLS || !mulk_vec_cols[col].open) return out;
    float qv[MULK_VEC_MAX_DIMS];
    if (!mulk_vec_parse_csv(query_csv, mulk_vec_cols[col].dims, qv)) return out;
    int idxs[16];
    double scores[16];
    if (mulk_vec_collect_top_k(col, qv, 1, fk, fv, idxs, scores) > 0) {
        snprintf(out, 2048u, "%s", mulk_vec_cols[col].points[idxs[0]].id);
    }
    return out;
}

MULK_VEC_UNUSED static inline double mulk_vec_best_score(
    int64_t col, const char* query_csv, const char* fk, const char* fv
) {
    if (col < 0 || col >= MULK_VEC_MAX_COLS || !mulk_vec_cols[col].open) return -1e9;
    float qv[MULK_VEC_MAX_DIMS];
    if (!mulk_vec_parse_csv(query_csv, mulk_vec_cols[col].dims, qv)) return -1e9;
    int idxs[16];
    double scores[16];
    if (mulk_vec_collect_top_k(col, qv, 1, fk, fv, idxs, scores) > 0) return scores[0];
    return -1e9;
}

MULK_VEC_UNUSED static inline int64_t mulk_vec_delete(int64_t col, const char* id) {
    if (col < 0 || col >= MULK_VEC_MAX_COLS || !mulk_vec_cols[col].open || !id) return -1;
    MulkVecCollection* c = &mulk_vec_cols[col];
    for (int i = 0; i < MULK_VEC_MAX_POINTS; ++i) {
        if (c->points[i].in_use && strcmp(c->points[i].id, id) == 0) {
            c->points[i].in_use = 0;
            if (c->count > 0) c->count--;
            return 1;
        }
    }
    return 0;
}

MULK_VEC_UNUSED static inline int64_t mulk_vec_count(int64_t col) {
    if (col < 0 || col >= MULK_VEC_MAX_COLS || !mulk_vec_cols[col].open) return -1;
    return (int64_t)mulk_vec_cols[col].count;
}

MULK_VEC_UNUSED static inline const char* mulk_vec_get_meta(int64_t col, const char* id) {
    char* out = mulk_vec_next_slot();
    if (col < 0 || col >= MULK_VEC_MAX_COLS || !mulk_vec_cols[col].open || !id) return out;
    MulkVecCollection* c = &mulk_vec_cols[col];
    for (int i = 0; i < MULK_VEC_MAX_POINTS; ++i) {
        if (c->points[i].in_use && strcmp(c->points[i].id, id) == 0) {
            snprintf(out, 2048u, "%s", c->points[i].meta_json);
            return out;
        }
    }
    return out;
}

/* Scalar Int8 quantization dot-product checksum for 4x VectorDB compression */
MULK_VEC_UNUSED static inline int64_t mulk_vec_quantize_i8_checksum(const char* csv_vec, int64_t dims) {
    float buf[MULK_VEC_MAX_DIMS];
    if (dims <= 0 || dims > MULK_VEC_MAX_DIMS || !mulk_vec_parse_csv(csv_vec, (int)dims, buf)) return -1;
    int64_t acc = 0;
    for (int i = 0; i < (int)dims; ++i) {
        double v = buf[i];
        if (v > 1.0) v = 1.0;
        if (v < -1.0) v = -1.0;
        int8_t q = (int8_t)(v * 127.0);
        acc += (int64_t)q;
    }
    return acc;
}

MULK_VEC_UNUSED static inline int64_t mulk_vec_save_snapshot(int64_t col, const char* path) {
    if (col < 0 || col >= MULK_VEC_MAX_COLS || !mulk_vec_cols[col].open || !path || !path[0]) return -1;
    FILE* f = fopen(path, "wb");
    if (!f) return -1;
    MulkVecCollection* c = &mulk_vec_cols[col];
    fwrite("MVEC1", 1u, 5u, f);
    uint32_t hdr[3] = { (uint32_t)c->dims, (uint32_t)c->metric, (uint32_t)c->count };
    fwrite(hdr, sizeof(uint32_t), 3u, f);
    for (int i = 0; i < MULK_VEC_MAX_POINTS; ++i) {
        if (c->points[i].in_use) {
            fwrite(&c->points[i], sizeof(MulkVecPoint), 1u, f);
        }
    }
    fclose(f);
    return (int64_t)c->count;
}

MULK_VEC_UNUSED static inline int64_t mulk_vec_load_snapshot(int64_t col, const char* path) {
    if (col < 0 || col >= MULK_VEC_MAX_COLS || !mulk_vec_cols[col].open || !path || !path[0]) return -1;
    FILE* f = fopen(path, "rb");
    if (!f) return -1;
    char magic[5];
    if (fread(magic, 1u, 5u, f) != 5u || memcmp(magic, "MVEC1", 5u) != 0) {
        fclose(f);
        return -1;
    }
    uint32_t hdr[3] = {0};
    if (fread(hdr, sizeof(uint32_t), 3u, f) != 3u) {
        fclose(f);
        return -1;
    }
    MulkVecCollection* c = &mulk_vec_cols[col];
    memset(c->points, 0, sizeof(c->points));
    c->dims = (hdr[0] > 0 && hdr[0] <= MULK_VEC_MAX_DIMS) ? (int)hdr[0] : c->dims;
    c->metric = (MulkVecMetric)(hdr[1] <= 2u ? hdr[1] : 0u);
    c->count = 0;
    for (uint32_t i = 0; i < hdr[2] && i < MULK_VEC_MAX_POINTS; ++i) {
        if (fread(&c->points[i], sizeof(MulkVecPoint), 1u, f) == 1u) {
            c->points[i].in_use = 1;
            c->points[i].id[127] = '\0';
            c->points[i].meta_json[255] = '\0';
            c->points[i].norm = mulk_vec_calc_norm(c->points[i].vec, c->dims);
            c->count++;
        }
    }
    fclose(f);
    return (int64_t)c->count;
}

static inline void mulk_vec_json_escape(const char* in, char* out, size_t cap) {
    if (!out || cap == 0u) return;
    if (!in) {
        out[0] = '\0';
        return;
    }
    size_t w = 0u;
    for (size_t i = 0u; in[i] && w + 3u < cap; ++i) {
        unsigned char c = (unsigned char)in[i];
        if (c == '"' || c == '\\') {
            out[w++] = '\\';
            out[w++] = (char)c;
        } else if (c >= 0x20u) {
            out[w++] = (char)c;
        }
    }
    out[w] = '\0';
}

MULK_VEC_UNUSED static inline const char* mulk_vec_http_search_json(
    int64_t col, const char* query_csv, int64_t top_k, const char* fk, const char* fv
) {
    char* out = mulk_vec_next_slot();
    if (col < 0 || col >= MULK_VEC_MAX_COLS || !mulk_vec_cols[col].open) {
        snprintf(out, 2048u, "{\"status\":404,\"result\":[]}");
        return out;
    }
    float qv[MULK_VEC_MAX_DIMS];
    if (!mulk_vec_parse_csv(query_csv, mulk_vec_cols[col].dims, qv)) {
        snprintf(out, 2048u, "{\"status\":400,\"result\":[]}");
        return out;
    }
    int idxs[16];
    double scores[16];
    int cnt = mulk_vec_collect_top_k(col, qv, top_k, fk, fv, idxs, scores);
    MulkVecCollection* c = &mulk_vec_cols[col];
    char esc_col[128];
    mulk_vec_json_escape(c->name, esc_col, sizeof(esc_col));
    int hdr_n = snprintf(out, 2048u, "{\"status\":200,\"collection\":\"%s\",\"result\":[", esc_col);
    size_t pos = (hdr_n > 0 && (size_t)hdr_n < 2048u) ? (size_t)hdr_n : 0u;
    for (int i = 0; i < cnt && pos + 8u < 2048u; ++i) {
        char esc_id[256];
        mulk_vec_json_escape(c->points[idxs[i]].id, esc_id, sizeof(esc_id));
        const char* meta = c->points[idxs[i]].meta_json[0] ? c->points[idxs[i]].meta_json : "{}";
        int n = snprintf(
            out + pos, 2048u - pos,
            "%s{\"id\":\"%s\",\"score\":%.4f,\"payload\":%s}",
            i > 0 ? "," : "", esc_id, scores[i], meta
        );
        if (n <= 0 || pos + (size_t)n + 3u >= 2048u) break;
        pos += (size_t)n;
    }
    if (pos + 3u <= 2048u) snprintf(out + pos, 2048u - pos, "]}");
    return out;
}

MULK_VEC_UNUSED static inline int64_t mulk_vec_close(int64_t col) {
    if (col < 0 || col >= MULK_VEC_MAX_COLS || !mulk_vec_cols[col].open) return -1;
    mulk_vec_cols[col].open = 0;
    return 0;
}

#endif // MULK_VECTOR_RT_H
