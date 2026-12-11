#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    int64_t* keys;
    int64_t* vals;
    uint8_t* states;
    int64_t len;
    int64_t cap;
} CMap;

static inline uint64_t hash_i64(int64_t k) {
    uint64_t x = (uint64_t)k;
    x ^= x >> 33;
    x *= 0xff51afd7ed558ccdULL;
    x ^= x >> 33;
    x *= 0xc4ceb9fe1a85ec53ULL;
    x ^= x >> 33;
    return x;
}

static void cmap_rehash(CMap* mp, int64_t ncap) {
    int64_t* nk = (int64_t*)malloc((size_t)ncap * sizeof(int64_t));
    int64_t* nv = (int64_t*)malloc((size_t)ncap * sizeof(int64_t));
    uint8_t* ns = (uint8_t*)calloc((size_t)ncap, 1);
    for (int64_t i = 0; i < mp->cap; ++i) {
        if (mp->states[i] == 1) {
            uint64_t idx = hash_i64(mp->keys[i]) & (uint64_t)(ncap - 1);
            while (ns[idx] == 1) idx = (idx + 1) & (uint64_t)(ncap - 1);
            nk[idx] = mp->keys[i];
            nv[idx] = mp->vals[i];
            ns[idx] = 1;
        }
    }
    free(mp->keys); free(mp->vals); free(mp->states);
    mp->keys = nk; mp->vals = nv; mp->states = ns; mp->cap = ncap;
}

static void cmap_set(CMap* mp, int64_t k, int64_t v) {
    if (mp->len * 2 >= mp->cap) cmap_rehash(mp, mp->cap ? mp->cap * 2 : 16);
    uint64_t idx = hash_i64(k) & (uint64_t)(mp->cap - 1);
    for (;;) {
        if (mp->states[idx] == 0) {
            mp->keys[idx] = k; mp->vals[idx] = v; mp->states[idx] = 1; mp->len++;
            return;
        }
        if (mp->states[idx] == 1 && mp->keys[idx] == k) {
            mp->vals[idx] = v;
            return;
        }
        idx = (idx + 1) & (uint64_t)(mp->cap - 1);
    }
}

static int64_t cmap_get_or(const CMap* mp, int64_t k, int64_t fb) {
    uint64_t idx = hash_i64(k) & (uint64_t)(mp->cap - 1);
    while (mp->states[idx] != 0) {
        if (mp->states[idx] == 1 && mp->keys[idx] == k) return mp->vals[idx];
        idx = (idx + 1) & (uint64_t)(mp->cap - 1);
    }
    return fb;
}

static int64_t run_round(int64_t r) {
    const int64_t n = 20000;
    int64_t cap = 16, len = 0;
    int64_t* xs = (int64_t*)malloc((size_t)cap * sizeof(int64_t));
    CMap mp = {0};
    for (int64_t i = 0; i < n; ++i) {
        int64_t k = (i * 2654435761LL + r) % 100000007LL;
        if (len >= cap) {
            cap *= 2;
            xs = (int64_t*)realloc(xs, (size_t)cap * sizeof(int64_t));
        }
        xs[len++] = k;
        cmap_set(&mp, k, (i * 3) + 7);
    }
    int64_t acc = 0;
    for (int64_t q = 0; q < 40000; ++q) {
        int64_t probe = xs[q % n];
        acc += cmap_get_or(&mp, probe, 0);
    }
    for (int64_t i = 0; i < len; ++i) {
        acc += (xs[i] % 97);
    }
    free(xs); free(mp.keys); free(mp.vals); free(mp.states);
    return acc;
}

int main(void) {
    int64_t total = 0;
    for (int64_t r = 0; r < 350; ++r) {
        total += run_round(r);
    }
    printf("BENCH sum=%lld\n", (long long)total);
    return 0;
}
