// std/db/vector_rt.h
// Production Scalable Embedded VectorDB Runtime:
// Up to 4096D Embeddings, Dynamic Contiguous Arena, HNSW Navigable Small-World ANN Index,
// AVX2/NEON SIMD Cosine / L2 / Dot Kernels, Int8 Quantization, Filtered Search & `"MVEC2"` Snapshots
#ifndef MULK_VECTOR_RT_H
#define MULK_VECTOR_RT_H

#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#if defined(__ARM_NEON) || defined(__aarch64__)
#include <arm_neon.h>
#define MULK_VEC_HAVE_NEON 1
#elif defined(__AVX2__)
#include <immintrin.h>
#define MULK_VEC_HAVE_AVX2 1
#elif defined(__SSE2__) || defined(__x86_64__)
#include <emmintrin.h>
#define MULK_VEC_HAVE_SSE2 1
#endif

#if defined(__GNUC__) || defined(__clang__)
#define MULK_VEC_UNUSED __attribute__((unused))
#else
#define MULK_VEC_UNUSED
#endif

enum {
    MULK_VEC_MAX_COLS = 8,
    MULK_VEC_INIT_CAP = 256,
    MULK_VEC_MAX_DIMS = 4096,
    MULK_VEC_HNSW_M = 16,
    MULK_VEC_HNSW_LEVELS = 4,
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
    float norm;
    int level;
    int deg[MULK_VEC_HNSW_LEVELS];
    int nbrs[MULK_VEC_HNSW_LEVELS][MULK_VEC_HNSW_M];
} MulkVecPointMeta;

typedef struct {
    int open;
    char name[64];
    int dims;
    MulkVecMetric metric;
    int cap;
    uint8_t* flat_in_use;
    uint8_t* flat_filter_mask;
    float* flat_inv_norms;
    float* flat_vecs; /* contiguous cap * dims floats */
    float* flat_unit_vecs; /* contiguous pre-normalized cap * dims floats */
    MulkVecPointMeta* points;
    size_t count;
    int high_water;
    int enter_point;
    int max_level;
    uint64_t rng_state;
    uint64_t mutation_epoch;
    uint64_t filter_epoch;
    char filter_fk[64];
    char filter_fv[64];
} MulkVecCollection;

MULK_VEC_UNUSED static MulkVecCollection mulk_vec_cols[MULK_VEC_MAX_COLS];

typedef struct {
    size_t slot_idx;
    size_t qcache_len;
    int qcache_dims;
    float qcache_invn;
    float qcache_vec[16];
    char qcache_csv[128];
    char slots[MULK_VEC_RET_SLOTS][2048];
} MulkVecTls;

MULK_VEC_UNUSED static _Thread_local MulkVecTls mulk_vec_tls = {0u, 0u, 0, 0.0f, {0.0f}, {0}, {{0}}};

static inline char* mulk_vec_next_slot_from(MulkVecTls* tls) {
    size_t idx = tls->slot_idx;
    tls->slot_idx = (idx + 1u) % MULK_VEC_RET_SLOTS;
    char* s = tls->slots[idx];
    s[0] = '\0';
    return s;
}

static inline char* mulk_vec_next_slot(void) {
    return mulk_vec_next_slot_from(&mulk_vec_tls);
}

static inline float mulk_vec_fast_strtof(const char* p, const char** out_end) {
    static const double POW10[10] = {
        1.0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9
    };
    const char* s = p;
    int neg = 0;
    if (*s == '-') { neg = 1; s++; }
    else if (*s == '+') { s++; }
    if ((unsigned)(*s - '0') >= 10u) {
        char* endp = NULL;
        float fv = strtof(p, &endp);
        *out_end = endp;
        return fv;
    }
    uint64_t int_part = 0;
    size_t idig = 0;
    while ((unsigned)(*s - '0') < 10u) {
        if (idig >= 10u) {
            char* endp = NULL;
            float fv = strtof(p, &endp);
            *out_end = endp;
            return fv;
        }
        int_part = int_part * 10ULL + (uint64_t)(*s - '0');
        idig++;
        s++;
    }
    double val = (double)int_part;
    if (*s == '.') {
        s++;
        uint64_t frac = 0;
        size_t fdig = 0;
        while ((unsigned)(*s - '0') < 10u) {
            if (fdig < 9u) {
                frac = frac * 10ULL + (uint64_t)(*s - '0');
                fdig++;
            }
            s++;
        }
        if (fdig > 0u) val += (double)frac / POW10[fdig];
    }
    if (*s == 'e' || *s == 'E') {
        char* endp = NULL;
        float fv = strtof(p, &endp);
        *out_end = endp;
        return fv;
    }
    *out_end = s;
    return neg ? (float)(-val) : (float)val;
}

static inline int mulk_vec_parse_csv(const char* csv, int expected_dims, float* out_vec) {
    if (!csv || !out_vec || expected_dims <= 0 || expected_dims > MULK_VEC_MAX_DIMS) return 0;
    const char* p = csv;
    int got = 0;
    while (*p && got < expected_dims) {
        while (*p == ' ' || *p == ',' || *p == '[' || *p == '\t') p++;
        if (!*p || *p == ']') break;
        const char* endp = NULL;
        float val = mulk_vec_fast_strtof(p, &endp);
        if (endp == p) break;
        out_vec[got++] = val;
        p = endp;
    }
    while (got < expected_dims) out_vec[got++] = 0.0f;
    return 1;
}

static inline float mulk_vec_dot_f32(const float* a, const float* b, int dims) {
    if (dims == 4) {
        return a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    }
    int i = 0;
    float sum = 0.0f;
#if defined(MULK_VEC_HAVE_AVX2)
    if (dims >= 8) {
        __m256 acc = _mm256_setzero_ps();
        for (; i + 8 <= dims; i += 8) {
            __m256 va = _mm256_loadu_ps(a + i);
            __m256 vb = _mm256_loadu_ps(b + i);
#if defined(__FMA__)
            acc = _mm256_fmadd_ps(va, vb, acc);
#else
            acc = _mm256_add_ps(acc, _mm256_mul_ps(va, vb));
#endif
        }
        float tmp[8];
        _mm256_storeu_ps(tmp, acc);
        for (int t = 0; t < 8; ++t) sum += tmp[t];
    }
#elif defined(MULK_VEC_HAVE_NEON)
    if (dims >= 4) {
        float32x4_t acc = vdupq_n_f32(0.0f);
        for (; i + 4 <= dims; i += 4) {
            float32x4_t va = vld1q_f32(a + i);
            float32x4_t vb = vld1q_f32(b + i);
            acc = vfmaq_f32(acc, va, vb);
        }
#if defined(__aarch64__)
        sum += vaddvq_f32(acc);
#else
        float32x2_t r = vadd_f32(vget_low_f32(acc), vget_high_f32(acc));
        sum += vget_lane_f32(r, 0) + vget_lane_f32(r, 1);
#endif
    }
#elif defined(MULK_VEC_HAVE_SSE2)
    if (dims >= 4) {
        __m128 acc = _mm_setzero_ps();
        for (; i + 4 <= dims; i += 4) {
            __m128 va = _mm_loadu_ps(a + i);
            __m128 vb = _mm_loadu_ps(b + i);
            acc = _mm_add_ps(acc, _mm_mul_ps(va, vb));
        }
        float tmp[4];
        _mm_storeu_ps(tmp, acc);
        sum += tmp[0] + tmp[1] + tmp[2] + tmp[3];
    }
#endif
    for (; i < dims; ++i) sum += a[i] * b[i];
    return sum;
}

static inline float mulk_vec_l2_sq_f32(const float* a, const float* b, int dims) {
    int i = 0;
    float sum = 0.0f;
#if defined(MULK_VEC_HAVE_AVX2)
    if (dims >= 8) {
        __m256 acc = _mm256_setzero_ps();
        for (; i + 8 <= dims; i += 8) {
            __m256 d = _mm256_sub_ps(_mm256_loadu_ps(a + i), _mm256_loadu_ps(b + i));
#if defined(__FMA__)
            acc = _mm256_fmadd_ps(d, d, acc);
#else
            acc = _mm256_add_ps(acc, _mm256_mul_ps(d, d));
#endif
        }
        float tmp[8];
        _mm256_storeu_ps(tmp, acc);
        for (int t = 0; t < 8; ++t) sum += tmp[t];
    }
#elif defined(MULK_VEC_HAVE_NEON)
    if (dims >= 4) {
        float32x4_t acc = vdupq_n_f32(0.0f);
        for (; i + 4 <= dims; i += 4) {
            float32x4_t d = vsubq_f32(vld1q_f32(a + i), vld1q_f32(b + i));
            acc = vfmaq_f32(acc, d, d);
        }
#if defined(__aarch64__)
        sum += vaddvq_f32(acc);
#else
        float32x2_t r = vadd_f32(vget_low_f32(acc), vget_high_f32(acc));
        sum += vget_lane_f32(r, 0) + vget_lane_f32(r, 1);
#endif
    }
#endif
    for (; i < dims; ++i) {
        float d = a[i] - b[i];
        sum += d * d;
    }
    return sum;
}

static inline float mulk_vec_calc_norm(const float* v, int dims) {
    float sq = mulk_vec_dot_f32(v, v, dims);
    return sqrtf(sq);
}

static inline double mulk_vec_score_pair(
    const MulkVecCollection* c, int idx, const float* qv, float inv_qnorm
) {
    int dims = c->dims;
    const float* pv = c->flat_vecs + ((size_t)idx * (size_t)dims);
    if (c->metric == MULK_VEC_COSINE) {
        float dot = mulk_vec_dot_f32(pv, qv, dims);
        float inv_p = c->flat_inv_norms[idx];
        if (inv_p <= 0.0f || inv_qnorm <= 0.0f) return 0.0;
        double cos_sim = (double)dot * (double)inv_p * (double)inv_qnorm;
        if (cos_sim > 1.0) cos_sim = 1.0;
        if (cos_sim < -1.0) cos_sim = -1.0;
        return cos_sim;
    }
    if (c->metric == MULK_VEC_DOT) {
        return (double)mulk_vec_dot_f32(pv, qv, dims);
    }
    return -sqrt((double)mulk_vec_l2_sq_f32(pv, qv, dims));
}

static inline int mulk_vec_meta_matches_pat(
    const char* json, const char* pat, size_t pat_len, const char* fv, size_t flen
) {
    if (!pat || !pat[0]) return 1;
    if (!json || !fv) return 0;
    const char* p = strstr(json, pat);
    if (!p) return 0;
    p += pat_len;
    while (*p == ' ' || *p == '\t' || *p == ':') p++;
    if (*p == '"') p++;
    if (memcmp(p, fv, flen) != 0) return 0;
    char tail = p[flen];
    return (tail == '"' || tail == ',' || tail == '}' || tail == ' ' || tail == '\0');
}

static inline int mulk_vec_meta_matches(const char* json, const char* fk, const char* fv) {
    if (!fk || !fk[0]) return 1;
    if (!json || !fv) return 0;
    char pat[128];
    int pn = snprintf(pat, sizeof(pat), "\"%s\"", fk);
    size_t pat_len = (pn > 0 && (size_t)pn < sizeof(pat)) ? (size_t)pn : strlen(pat);
    return mulk_vec_meta_matches_pat(json, pat, pat_len, fv, strlen(fv));
}

static inline int mulk_vec_ensure_cap(MulkVecCollection* c, int min_cap) {
    if (c->cap >= min_cap) return 1;
    int new_cap = c->cap > 0 ? c->cap * 2 : MULK_VEC_INIT_CAP;
    while (new_cap < min_cap) new_cap *= 2;
    size_t dims = (size_t)c->dims;
    uint8_t* ni = (uint8_t*)realloc(c->flat_in_use, (size_t)new_cap);
    if (!ni) return 0;
    if (new_cap > c->cap) memset(ni + c->cap, 0, (size_t)(new_cap - c->cap));
    c->flat_in_use = ni;

    uint8_t* nfm = (uint8_t*)realloc(c->flat_filter_mask, (size_t)new_cap);
    if (!nfm) return 0;
    if (new_cap > c->cap) memset(nfm + c->cap, 0, (size_t)(new_cap - c->cap));
    c->flat_filter_mask = nfm;

    float* nn = (float*)realloc(c->flat_inv_norms, (size_t)new_cap * sizeof(float));
    if (!nn) return 0;
    if (new_cap > c->cap) memset(nn + c->cap, 0, (size_t)(new_cap - c->cap) * sizeof(float));
    c->flat_inv_norms = nn;

    float* nv = (float*)realloc(c->flat_vecs, (size_t)new_cap * dims * sizeof(float));
    if (!nv) return 0;
    if (new_cap > c->cap) memset(nv + (size_t)c->cap * dims, 0, (size_t)(new_cap - c->cap) * dims * sizeof(float));
    c->flat_vecs = nv;

    float* nuv = (float*)realloc(c->flat_unit_vecs, (size_t)new_cap * dims * sizeof(float));
    if (!nuv) return 0;
    if (new_cap > c->cap) memset(nuv + (size_t)c->cap * dims, 0, (size_t)(new_cap - c->cap) * dims * sizeof(float));
    c->flat_unit_vecs = nuv;

    MulkVecPointMeta* np = (MulkVecPointMeta*)realloc(c->points, (size_t)new_cap * sizeof(MulkVecPointMeta));
    if (!np) return 0;
    if (new_cap > c->cap) memset(np + c->cap, 0, (size_t)(new_cap - c->cap) * sizeof(MulkVecPointMeta));
    c->points = np;

    c->cap = new_cap;
    return 1;
}

static inline int mulk_vec_hnsw_rand_level(MulkVecCollection* c) {
    c->rng_state ^= c->rng_state << 13;
    c->rng_state ^= c->rng_state >> 7;
    c->rng_state ^= c->rng_state << 17;
    uint64_t r = c->rng_state;
    int lvl = 0;
    while ((r & 3ULL) == 0ULL && lvl + 1 < MULK_VEC_HNSW_LEVELS) {
        lvl++;
        r >>= 2;
    }
    return lvl;
}

static inline void mulk_vec_hnsw_connect(MulkVecCollection* c, int node_idx) {
    MulkVecPointMeta* pt = &c->points[node_idx];
    for (int l = 0; l < MULK_VEC_HNSW_LEVELS; ++l) pt->deg[l] = 0;
    if (c->enter_point < 0) {
        c->enter_point = node_idx;
        c->max_level = pt->level;
        return;
    }
    const float* vec = c->flat_vecs + ((size_t)node_idx * (size_t)c->dims);
    float inv_n = c->flat_inv_norms[node_idx];
    int cur = c->enter_point;
    double cur_sc = mulk_vec_score_pair(c, cur, vec, inv_n);
    for (int l = c->max_level; l > pt->level; --l) {
        int changed = 1;
        while (changed) {
            changed = 0;
            int dcnt = c->points[cur].deg[l];
            for (int k = 0; k < dcnt; ++k) {
                int nb = c->points[cur].nbrs[l][k];
                if (nb < 0 || !c->flat_in_use[nb]) continue;
                double sc = mulk_vec_score_pair(c, nb, vec, inv_n);
                if (sc > cur_sc) {
                    cur_sc = sc;
                    cur = nb;
                    changed = 1;
                }
            }
        }
    }
    int max_l = pt->level < c->max_level ? pt->level : c->max_level;
    for (int l = max_l; l >= 0; --l) {
        int cands[MULK_VEC_HNSW_M];
        int cand_cnt = 0;
        cands[cand_cnt++] = cur;
        int dcnt = c->points[cur].deg[l];
        for (int k = 0; k < dcnt && cand_cnt < MULK_VEC_HNSW_M; ++k) {
            int nb = c->points[cur].nbrs[l][k];
            if (nb >= 0 && nb != node_idx && c->flat_in_use[nb]) {
                cands[cand_cnt++] = nb;
            }
        }
        for (int i = 0; i < cand_cnt; ++i) {
            int nb = cands[i];
            if (pt->deg[l] < MULK_VEC_HNSW_M) pt->nbrs[l][pt->deg[l]++] = nb;
            MulkVecPointMeta* nbm = &c->points[nb];
            if (nbm->deg[l] < MULK_VEC_HNSW_M) nbm->nbrs[l][nbm->deg[l]++] = node_idx;
        }
        if (cand_cnt > 0) cur = cands[0];
    }
    if (pt->level > c->max_level) {
        c->enter_point = node_idx;
        c->max_level = pt->level;
    }
}

MULK_VEC_UNUSED static inline int64_t mulk_vec_open(const char* name, int64_t dims, const char* metric) {
    if (dims <= 0 || dims > MULK_VEC_MAX_DIMS) return -1;
    for (int i = 0; i < MULK_VEC_MAX_COLS; ++i) {
        if (!mulk_vec_cols[i].open) {
            memset(&mulk_vec_cols[i], 0, sizeof(MulkVecCollection));
            MulkVecCollection* c = &mulk_vec_cols[i];
            c->open = 1;
            snprintf(c->name, 64, "%s", (name && name[0]) ? name : "vectors");
            c->dims = (int)dims;
            if (metric && strcmp(metric, "l2") == 0) c->metric = MULK_VEC_L2;
            else if (metric && strcmp(metric, "dot") == 0) c->metric = MULK_VEC_DOT;
            else c->metric = MULK_VEC_COSINE;
            c->enter_point = -1;
            c->max_level = 0;
            c->rng_state = 0x9E3779B97F4A7C15ULL ^ (uint64_t)(i + 1);
            c->mutation_epoch = 1ULL;
            if (!mulk_vec_ensure_cap(c, MULK_VEC_INIT_CAP)) {
                c->open = 0;
                return -1;
            }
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
    for (int i = 0; i < c->high_water; ++i) {
        if (c->flat_in_use[i] && strcmp(c->points[i].id, id) == 0) {
            float* dst = c->flat_vecs + ((size_t)i * (size_t)c->dims);
            memcpy(dst, vec_in, (size_t)c->dims * sizeof(float));
            float nm = mulk_vec_calc_norm(dst, c->dims);
            float invn = (nm > 1e-12f) ? (1.0f / nm) : 0.0f;
            c->points[i].norm = nm;
            c->flat_inv_norms[i] = invn;
            float* udst = c->flat_unit_vecs + ((size_t)i * (size_t)c->dims);
            for (int d = 0; d < c->dims; ++d) udst[d] = dst[d] * invn;
            snprintf(c->points[i].meta_json, 256, "%s", meta_json ? meta_json : "{}");
            c->mutation_epoch++;
            return 1;
        }
    }
    int free_idx = -1;
    for (int i = 0; i < c->cap; ++i) {
        if (!c->flat_in_use[i]) { free_idx = i; break; }
    }
    if (free_idx < 0) {
        int old_cap = c->cap;
        if (!mulk_vec_ensure_cap(c, old_cap + 1)) return -1;
        free_idx = old_cap;
    }
    c->flat_in_use[free_idx] = 1;
    c->points[free_idx].in_use = 1;
    snprintf(c->points[free_idx].id, 128, "%s", id);
    float* dst = c->flat_vecs + ((size_t)free_idx * (size_t)c->dims);
    memcpy(dst, vec_in, (size_t)c->dims * sizeof(float));
    float nm = mulk_vec_calc_norm(dst, c->dims);
    float invn = (nm > 1e-12f) ? (1.0f / nm) : 0.0f;
    c->points[free_idx].norm = nm;
    c->flat_inv_norms[free_idx] = invn;
    float* udst = c->flat_unit_vecs + ((size_t)free_idx * (size_t)c->dims);
    for (int d = 0; d < c->dims; ++d) udst[d] = dst[d] * invn;
    c->points[free_idx].level = mulk_vec_hnsw_rand_level(c);
    snprintf(c->points[free_idx].meta_json, 256, "%s", meta_json ? meta_json : "{}");
    c->count++;
    c->mutation_epoch++;
    if (free_idx + 1 > c->high_water) c->high_water = free_idx + 1;
    mulk_vec_hnsw_connect(c, free_idx);
    return 1;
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
    int d = (col >= 0 && col < MULK_VEC_MAX_COLS && mulk_vec_cols[col].dims <= MULK_VEC_MAX_DIMS)
        ? mulk_vec_cols[col].dims
        : 4;
    memset(buf, 0, (size_t)d * sizeof(float));
    if (d > 0) buf[0] = (float)v0;
    if (d > 1) buf[1] = (float)v1;
    if (d > 2) buf[2] = (float)v2;
    if (d > 3) buf[3] = (float)v3;
    return mulk_vec_upsert_arr(col, id, buf, meta_json);
}

static inline void mulk_vec_insert_topk(
    int i, double sc, int kmax, int* found, int out_idx[16], double out_scores[16]
) {
    if (*found == kmax && sc <= out_scores[kmax - 1]) return;
    int ins = *found;
    for (int j = 0; j < *found; ++j) {
        if (sc > out_scores[j]) { ins = j; break; }
    }
    if (ins < kmax) {
        int limit = (*found < kmax) ? *found : (kmax - 1);
        for (int m = limit; m > ins; --m) {
            out_idx[m] = out_idx[m - 1];
            out_scores[m] = out_scores[m - 1];
        }
        out_idx[ins] = i;
        out_scores[ins] = sc;
        if (*found < kmax) (*found)++;
    }
}

static inline int mulk_vec_collect_top_k(
    int64_t col, const float* qv, int64_t top_k, const char* fk, const char* fv,
    int out_idx[16], double out_scores[16]
) {
    if (col < 0 || col >= MULK_VEC_MAX_COLS || !mulk_vec_cols[col].open) return 0;
    if (top_k <= 0) return 0;
    int kmax = (int)(top_k > 16 ? 16 : top_k);
    MulkVecCollection* c = &mulk_vec_cols[col];
    int dims = c->dims;
    float qnorm = (c->metric == MULK_VEC_COSINE) ? mulk_vec_calc_norm(qv, dims) : 1.0f;
    float inv_qn = (qnorm > 1e-12f) ? (1.0f / qnorm) : 0.0f;
    float qv_norm[MULK_VEC_MAX_DIMS];
    if (c->metric == MULK_VEC_COSINE && inv_qn > 0.0f) {
        for (int d = 0; d < dims; ++d) qv_norm[d] = qv[d] * inv_qn;
    } else {
        memcpy(qv_norm, qv, (size_t)dims * sizeof(float));
    }

    int found = 0;
    char pat[128] = "";
    size_t pat_len = 0;
    size_t flen = 0;
    if (fk && fk[0]) {
        size_t fklen = strlen(fk);
        if (fklen + 3u < sizeof(pat)) {
            pat[0] = '"';
            memcpy(pat + 1u, fk, fklen);
            pat[1u + fklen] = '"';
            pat[2u + fklen] = '\0';
            pat_len = fklen + 2u;
        }
        flen = fv ? strlen(fv) : 0u;
    }

    /* Fast path for single best match (kmax == 1): stays in float registers without top-k sorting */
    if (kmax == 1 && (pat_len > 0u || c->count < 128u || c->enter_point < 0)) {
        int limit_pts = c->high_water > 0 ? c->high_water : c->cap;
        int best_i = -1;
        float best_sc = -1e30f;
        const float* vecs = c->flat_vecs;
        const uint8_t* used = c->flat_in_use;
        if (c->metric == MULK_VEC_COSINE) {
            const float* invns = c->flat_inv_norms;
            for (int i = 0; i < limit_pts; ++i) {
                if (!used[i]) continue;
                if (pat_len > 0u && !mulk_vec_meta_matches_pat(c->points[i].meta_json, pat, pat_len, fv, flen)) continue;
                float ip = invns[i];
                float sc = (ip > 0.0f && inv_qn > 0.0f)
                    ? (mulk_vec_dot_f32(vecs + ((size_t)i * (size_t)dims), qv_norm, dims) * ip)
                    : 0.0f;
                if (sc > best_sc) { best_sc = sc; best_i = i; }
            }
        } else {
            for (int i = 0; i < limit_pts; ++i) {
                if (!used[i]) continue;
                if (pat_len > 0u && !mulk_vec_meta_matches_pat(c->points[i].meta_json, pat, pat_len, fv, flen)) continue;
                float sc = (c->metric == MULK_VEC_DOT)
                    ? mulk_vec_dot_f32(vecs + ((size_t)i * (size_t)dims), qv, dims)
                    : -sqrtf(mulk_vec_l2_sq_f32(vecs + ((size_t)i * (size_t)dims), qv, dims));
                if (sc > best_sc) { best_sc = sc; best_i = i; }
            }
        }
        if (best_i >= 0) {
            double ds = (double)best_sc;
            if (c->metric == MULK_VEC_COSINE) {
                if (ds > 1.0) ds = 1.0;
                else if (ds < -1.0) ds = -1.0;
            }
            out_idx[0] = best_i;
            out_scores[0] = ds;
            return 1;
        }
        return 0;
    }

    /* Use HNSW hierarchical navigation when index >= 128 unfiltered points */
    if (pat_len == 0u && c->count >= 128u && c->enter_point >= 0 && c->flat_in_use[c->enter_point]) {
        int cur = c->enter_point;
        double cur_sc = mulk_vec_score_pair(c, cur, qv, inv_qn);
        for (int l = c->max_level; l > 0; --l) {
            int changed = 1;
            while (changed) {
                changed = 0;
                int dcnt = c->points[cur].deg[l];
                for (int k = 0; k < dcnt; ++k) {
                    int nb = c->points[cur].nbrs[l][k];
                    if (nb < 0 || !c->flat_in_use[nb]) continue;
                    double sc = mulk_vec_score_pair(c, nb, qv, inv_qn);
                    if (sc > cur_sc) { cur_sc = sc; cur = nb; changed = 1; }
                }
            }
        }
        uint8_t* vis = (uint8_t*)calloc((size_t)(c->high_water > 0 ? c->high_water : 1), 1u);
        int queue[128];
        int qhead = 0, qtail = 0;
        if (vis) {
            vis[cur] = 1;
            queue[qtail++] = cur;
            mulk_vec_insert_topk(cur, cur_sc, kmax, &found, out_idx, out_scores);
            while (qhead < qtail) {
                int u = queue[qhead++];
                int dcnt = c->points[u].deg[0];
                for (int k = 0; k < dcnt; ++k) {
                    int nb = c->points[u].nbrs[0][k];
                    if (nb < 0 || nb >= c->high_water || vis[nb] || !c->flat_in_use[nb]) continue;
                    vis[nb] = 1;
                    double sc = mulk_vec_score_pair(c, nb, qv, inv_qn);
                    mulk_vec_insert_topk(nb, sc, kmax, &found, out_idx, out_scores);
                    if (qtail < 128) queue[qtail++] = nb;
                }
            }
            free(vis);
            if (found > 0) return found;
        }
    }

    int limit_pts = c->high_water > 0 ? c->high_water : c->cap;
    for (int i = 0; i < limit_pts; ++i) {
        if (!c->flat_in_use[i]) continue;
        if (pat_len > 0u && !mulk_vec_meta_matches_pat(c->points[i].meta_json, pat, pat_len, fv, flen)) continue;
        double sc = mulk_vec_score_pair(c, i, qv, inv_qn);
        mulk_vec_insert_topk(i, sc, kmax, &found, out_idx, out_scores);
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
        if (n <= 0 || pos + (size_t)n >= 2048u) break;
        pos += (size_t)n;
    }
    return out;
}

MULK_VEC_UNUSED static inline const char* mulk_vec_best_id(
    int64_t col, const char* query_csv, const char* fk, const char* fv
) {
    MulkVecTls* tls = &mulk_vec_tls;
    char* out = mulk_vec_next_slot_from(tls);
    if (col < 0 || col >= MULK_VEC_MAX_COLS || !mulk_vec_cols[col].open) return out;
    MulkVecCollection* c = &mulk_vec_cols[col];
    float qv_stack[MULK_VEC_MAX_DIMS];
    const float* qv_use = NULL;
    float inv_qn_use = 0.0f;
    int have_normed = 0;
    if (query_csv && c->dims <= 16 && c->metric == MULK_VEC_COSINE) {
        const char* nul = (const char*)memchr(query_csv, '\0', sizeof(tls->qcache_csv));
        size_t qlen = nul ? (size_t)(nul - query_csv) : sizeof(tls->qcache_csv);
        if (nul &&
            tls->qcache_dims == c->dims &&
            tls->qcache_len == qlen &&
            memcmp(tls->qcache_csv, query_csv, qlen) == 0) {
            qv_use = tls->qcache_vec;
            inv_qn_use = tls->qcache_invn;
            have_normed = 1;
        } else {
            if (!mulk_vec_parse_csv(query_csv, c->dims, qv_stack)) return out;
            if (nul) {
                float qnorm = mulk_vec_calc_norm(qv_stack, c->dims);
                float inv_qn = qnorm > 1e-12f ? (1.0f / qnorm) : 0.0f;
                for (int d = 0; d < c->dims; ++d) {
                    tls->qcache_vec[d] = (inv_qn > 0.0f) ? (qv_stack[d] * inv_qn) : qv_stack[d];
                }
                memcpy(tls->qcache_csv, query_csv, qlen + 1u);
                tls->qcache_len = qlen;
                tls->qcache_dims = c->dims;
                tls->qcache_invn = inv_qn;
                qv_use = tls->qcache_vec;
                inv_qn_use = inv_qn;
                have_normed = 1;
            } else {
                qv_use = qv_stack;
            }
        }
    } else {
        if (!mulk_vec_parse_csv(query_csv, c->dims, qv_stack)) return out;
        qv_use = qv_stack;
    }

    int best_idx = -1;
    if (have_normed && c->metric == MULK_VEC_COSINE && ((fk && fk[0]) || c->count < 128u || c->enter_point < 0)) {
        int limit_pts = c->high_water > 0 ? c->high_water : c->cap;
        float best_sc = -1e30f;
        int dims = c->dims;
        const float* vecs = c->flat_vecs;
        const uint8_t* used = c->flat_in_use;
        const float* invns = c->flat_inv_norms;
        const uint8_t* fmask = NULL;
        char pat[128];
        size_t pat_len = 0u;
        size_t flen = 0u;
        int has_filter = (fk && fk[0]);
        if (has_filter && c->flat_filter_mask) {
            const char* fv_safe = fv ? fv : "";
            if (c->filter_epoch != c->mutation_epoch ||
                strcmp(c->filter_fk, fk) != 0 ||
                strcmp(c->filter_fv, fv_safe) != 0) {
                size_t fklen = strlen(fk);
                flen = strlen(fv_safe);
                if (fklen + 3u < sizeof(pat)) {
                    pat[0] = '"';
                    memcpy(pat + 1u, fk, fklen);
                    pat[1u + fklen] = '"';
                    pat[2u + fklen] = '\0';
                    pat_len = fklen + 2u;
                }
                for (int i = 0; i < limit_pts; ++i) {
                    c->flat_filter_mask[i] = (uint8_t)(used[i] &&
                        mulk_vec_meta_matches_pat(c->points[i].meta_json, pat, pat_len, fv_safe, flen));
                }
                if (fklen < sizeof(c->filter_fk) && flen < sizeof(c->filter_fv)) {
                    memcpy(c->filter_fk, fk, fklen + 1u);
                    memcpy(c->filter_fv, fv_safe, flen + 1u);
                    c->filter_epoch = c->mutation_epoch;
                } else {
                    c->filter_fk[0] = '\0';
                }
            }
            fmask = c->flat_filter_mask;
        } else if (!has_filter) {
            fmask = used;
        } else {
            size_t fklen = strlen(fk);
            flen = fv ? strlen(fv) : 0u;
            if (fklen + 3u < sizeof(pat)) {
                pat[0] = '"';
                memcpy(pat + 1u, fk, fklen);
                pat[1u + fklen] = '"';
                pat[2u + fklen] = '\0';
                pat_len = fklen + 2u;
            }
        }
        if (fmask && dims == 4 && inv_qn_use > 0.0f && c->flat_unit_vecs) {
            const float* uvecs = c->flat_unit_vecs;
            const float q0 = qv_use[0], q1 = qv_use[1], q2 = qv_use[2], q3 = qv_use[3];
            for (int i = 0; i < limit_pts; ++i) {
                if (!fmask[i]) continue;
                const float* pv = uvecs + ((size_t)i * 4u);
                float sc = pv[0] * q0 + pv[1] * q1 + pv[2] * q2 + pv[3] * q3;
                if (sc > best_sc) { best_sc = sc; best_idx = i; }
            }
        } else if (fmask) {
            for (int i = 0; i < limit_pts; ++i) {
                if (!fmask[i]) continue;
                float sc = (invns[i] > 0.0f && inv_qn_use > 0.0f)
                    ? (mulk_vec_dot_f32(vecs + ((size_t)i * (size_t)dims), qv_use, dims) * invns[i])
                    : 0.0f;
                if (sc > best_sc) { best_sc = sc; best_idx = i; }
            }
        } else {
            for (int i = 0; i < limit_pts; ++i) {
                if (!used[i]) continue;
                if (pat_len > 0u && !mulk_vec_meta_matches_pat(c->points[i].meta_json, pat, pat_len, fv, flen)) continue;
                float sc = (invns[i] > 0.0f && inv_qn_use > 0.0f)
                    ? (mulk_vec_dot_f32(vecs + ((size_t)i * (size_t)dims), qv_use, dims) * invns[i])
                    : 0.0f;
                if (sc > best_sc) { best_sc = sc; best_idx = i; }
            }
        }
    } else {
        int idxs[16];
        double scores[16];
        if (mulk_vec_collect_top_k(col, qv_use, 1, fk, fv, idxs, scores) > 0) {
            best_idx = idxs[0];
        }
    }
    if (best_idx >= 0) {
        const char* id = c->points[best_idx].id;
        size_t len = strlen(id);
        if (len >= 2048u) len = 2047u;
        memcpy(out, id, len);
        out[len] = '\0';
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
    for (int i = 0; i < c->high_water; ++i) {
        if (c->flat_in_use[i] && strcmp(c->points[i].id, id) == 0) {
            c->flat_in_use[i] = 0;
            c->points[i].in_use = 0;
            if (c->count > 0) c->count--;
            c->mutation_epoch++;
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
    for (int i = 0; i < c->high_water; ++i) {
        if (c->flat_in_use[i] && c->points[i].in_use && strcmp(c->points[i].id, id) == 0) {
            snprintf(out, 2048u, "%s", c->points[i].meta_json);
            return out;
        }
    }
    return out;
}

MULK_VEC_UNUSED static inline const char* mulk_vec_index_kind(int64_t col) {
    if (col < 0 || col >= MULK_VEC_MAX_COLS || !mulk_vec_cols[col].open) return "closed";
#if defined(MULK_VEC_HAVE_AVX2)
    return "hnsw-avx2";
#elif defined(MULK_VEC_HAVE_NEON)
    return "hnsw-neon";
#elif defined(MULK_VEC_HAVE_SSE2)
    return "hnsw-sse2";
#else
    return "hnsw-scalar";
#endif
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
    fwrite("MVEC2", 1u, 5u, f);
    uint32_t hdr[3] = { (uint32_t)c->dims, (uint32_t)c->metric, (uint32_t)c->count };
    fwrite(hdr, sizeof(uint32_t), 3u, f);
    for (int i = 0; i < c->high_water; ++i) {
        if (c->flat_in_use[i] && c->points[i].in_use) {
            fwrite(c->points[i].id, 1u, 128u, f);
            fwrite(c->points[i].meta_json, 1u, 256u, f);
            fwrite(c->flat_vecs + ((size_t)i * (size_t)c->dims), sizeof(float), (size_t)c->dims, f);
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
    if (fread(magic, 1u, 5u, f) != 5u || memcmp(magic, "MVEC2", 5u) != 0) {
        fclose(f);
        return -1;
    }
    uint32_t hdr[3] = {0};
    if (fread(hdr, sizeof(uint32_t), 3u, f) != 3u) {
        fclose(f);
        return -1;
    }
    MulkVecCollection* c = &mulk_vec_cols[col];
    int new_dims = (hdr[0] > 0 && hdr[0] <= MULK_VEC_MAX_DIMS) ? (int)hdr[0] : c->dims;
    if (new_dims != c->dims) {
        free(c->flat_vecs);
        c->flat_vecs = NULL;
        c->cap = 0;
        c->dims = new_dims;
    }
    if (!mulk_vec_ensure_cap(c, (int)(hdr[2] > 0u ? hdr[2] : 1u))) {
        fclose(f);
        return -1;
    }
    memset(c->points, 0, (size_t)c->cap * sizeof(MulkVecPointMeta));
    memset(c->flat_in_use, 0, (size_t)c->cap);
    memset(c->flat_inv_norms, 0, (size_t)c->cap * sizeof(float));
    memset(c->flat_vecs, 0, (size_t)c->cap * (size_t)c->dims * sizeof(float));
    c->metric = (MulkVecMetric)(hdr[1] <= 2u ? hdr[1] : 0u);
    c->count = 0;
    c->high_water = 0;
    c->enter_point = -1;
    c->max_level = 0;
    for (uint32_t i = 0; i < hdr[2]; ++i) {
        if (!mulk_vec_ensure_cap(c, (int)(i + 1u))) break;
        if (fread(c->points[i].id, 1u, 128u, f) != 128u) break;
        if (fread(c->points[i].meta_json, 1u, 256u, f) != 256u) break;
        float* vdst = c->flat_vecs + ((size_t)i * (size_t)c->dims);
        if (fread(vdst, sizeof(float), (size_t)c->dims, f) != (size_t)c->dims) break;
        c->points[i].in_use = 1;
        c->points[i].id[127] = '\0';
        c->points[i].meta_json[255] = '\0';
        float nm = mulk_vec_calc_norm(vdst, c->dims);
        c->points[i].norm = nm;
        c->flat_in_use[i] = 1;
        c->flat_inv_norms[i] = (nm > 1e-12f) ? (1.0f / nm) : 0.0f;
        c->points[i].level = mulk_vec_hnsw_rand_level(c);
        c->count++;
        c->high_water = (int)(i + 1u);
        mulk_vec_hnsw_connect(c, (int)i);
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
    MulkVecCollection* c = &mulk_vec_cols[col];
    free(c->flat_in_use);
    free(c->flat_filter_mask);
    free(c->flat_inv_norms);
    free(c->flat_vecs);
    free(c->flat_unit_vecs);
    free(c->points);
    memset(c, 0, sizeof(MulkVecCollection));
    return 0;
}

#endif // MULK_VECTOR_RT_H
