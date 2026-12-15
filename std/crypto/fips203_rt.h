// std/crypto/fips203_rt.h
// @mulk-wcet-ns: 2500
// Zero-heap, constant-time ISO C17 NIST FIPS 202 (Keccak-f[1600], SHA3-256/512, SHAKE128/256)
// and NIST FIPS 203 ML-KEM-768 (Kyber768, k=3, n=256, q=3329) implementation.
#ifndef MULK_FIPS203_RT_H
#define MULK_FIPS203_RT_H

#include <stdatomic.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#if defined(__linux__)
#include <sys/random.h>
#elif defined(_WIN32)
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <winsock2.h>
#include <windows.h>
#endif

#if defined(__GNUC__) || defined(__clang__)
#define MULK_PQ3_UNUSED __attribute__((unused))
#else
#define MULK_PQ3_UNUSED
#endif

#ifndef MULK_BYTES_DEFINED
#define MULK_BYTES_DEFINED 1
typedef struct MulkBytes {
    uint8_t* data;
    int64_t len;
    int64_t cap;
} MulkBytes;
#endif

/* ============================================================================
 * 1. NIST FIPS 202: Keccak-f[1600], SHA3-256, SHA3-512, SHAKE128, SHAKE256
 * ============================================================================ */

static const uint64_t MULK_KECCAKF_RC[24] = {
    0x0000000000000001ULL, 0x0000000000008082ULL, 0x800000000000808aULL, 0x8000000080008000ULL,
    0x000000000000808bULL, 0x0000000080000001ULL, 0x8000000080008081ULL, 0x8000000000008009ULL,
    0x000000000000008aULL, 0x0000000000000088ULL, 0x0000000080008009ULL, 0x000000008000000aULL,
    0x000000008000808bULL, 0x800000000000008bULL, 0x8000000000008089ULL, 0x8000000000008003ULL,
    0x8000000000008002ULL, 0x8000000000000080ULL, 0x000000000000800aULL, 0x800000008000000aULL,
    0x8000000080008081ULL, 0x8000000000008080ULL, 0x0000000080000001ULL, 0x8000000080008008ULL
};

static const unsigned MULK_KECCAK_ROTC[24] = {
    1u, 3u, 6u, 10u, 15u, 21u, 28u, 36u, 45u, 55u, 2u, 14u,
    27u, 41u, 56u, 8u, 25u, 43u, 62u, 18u, 39u, 61u, 20u, 44u
};

static const unsigned MULK_KECCAK_PILN[24] = {
    10u, 7u, 11u, 17u, 18u, 3u, 5u, 16u, 8u, 21u, 24u, 4u,
    15u, 23u, 19u, 13u, 12u, 2u, 20u, 14u, 22u, 9u, 6u, 1u
};

#define MULK_ROTL64(x, y) (((x) << (y)) | ((x) >> (64u - (y))))

/* Explicit non-eliminable wipe for transient key/plaintext/seed buffers */
MULK_PQ3_UNUSED static inline void mulk_pq_zeroize(volatile void* ptr, size_t len) {
    volatile uint8_t* p = (volatile uint8_t*)ptr;
    for (size_t i = 0; i < len; ++i) p[i] = 0u;
}

MULK_PQ3_UNUSED static inline uint64_t mulk_pq_load_le64(const uint8_t* p) {
    uint64_t v = 0;
    for (int i = 0; i < 8; ++i) v |= ((uint64_t)p[i]) << (i * 8);
    return v;
}

MULK_PQ3_UNUSED static inline void mulk_pq_store_le64(uint8_t* p, uint64_t v) {
    for (int i = 0; i < 8; ++i) p[i] = (uint8_t)((v >> (i * 8)) & 0xffu);
}

MULK_PQ3_UNUSED static inline void mulk_keccakf1600(uint64_t st[25]) {
    uint64_t bc[5];
    for (int r = 0; r < 24; ++r) {
        for (int i = 0; i < 5; ++i) {
            bc[i] = st[i] ^ st[i + 5] ^ st[i + 10] ^ st[i + 15] ^ st[i + 20];
        }
        for (int i = 0; i < 5; ++i) {
            uint64_t t = bc[(i + 4) % 5] ^ MULK_ROTL64(bc[(i + 1) % 5], 1u);
            for (int j = 0; j < 25; j += 5) st[j + i] ^= t;
        }
        uint64_t t = st[1];
        for (int i = 0; i < 24; ++i) {
            unsigned j = MULK_KECCAK_PILN[i];
            bc[0] = st[j];
            st[j] = MULK_ROTL64(t, MULK_KECCAK_ROTC[i]);
            t = bc[0];
        }
        for (int j = 0; j < 25; j += 5) {
            for (int i = 0; i < 5; ++i) bc[i] = st[j + i];
            for (int i = 0; i < 5; ++i) st[j + i] ^= (~bc[(i + 1) % 5]) & bc[(i + 2) % 5];
        }
        st[0] ^= MULK_KECCAKF_RC[r];
    }
}

typedef struct {
    uint64_t st[25];
    size_t rate;
    size_t pos;
    uint8_t buf[200];
} MulkShakeCtx;

MULK_PQ3_UNUSED static inline void mulk_keccak_init(MulkShakeCtx* ctx, size_t rate) {
    memset(ctx, 0, sizeof(*ctx));
    ctx->rate = rate;
}

MULK_PQ3_UNUSED static inline void mulk_keccak_absorb(
    MulkShakeCtx* ctx, const uint8_t* in, size_t len
) {
    for (size_t i = 0; i < len; ++i) {
        ctx->buf[ctx->pos++] ^= in[i];
        if (ctx->pos == ctx->rate) {
            for (size_t w = 0; w < ctx->rate / 8u; ++w) {
                ctx->st[w] ^= mulk_pq_load_le64(ctx->buf + w * 8u);
            }
            mulk_keccakf1600(ctx->st);
            memset(ctx->buf, 0, ctx->rate);
            ctx->pos = 0u;
        }
    }
}

MULK_PQ3_UNUSED static inline void mulk_keccak_finalize(MulkShakeCtx* ctx, uint8_t delim) {
    ctx->buf[ctx->pos] ^= delim;
    ctx->buf[ctx->rate - 1u] ^= 0x80u;
    for (size_t w = 0; w < ctx->rate / 8u; ++w) {
        ctx->st[w] ^= mulk_pq_load_le64(ctx->buf + w * 8u);
    }
    ctx->pos = ctx->rate; /* trigger permute on first squeeze */
}

MULK_PQ3_UNUSED static inline void mulk_keccak_squeeze_block(MulkShakeCtx* ctx, uint8_t* out_block) {
    mulk_keccakf1600(ctx->st);
    for (size_t w = 0; w < ctx->rate / 8u; ++w) {
        mulk_pq_store_le64(out_block + w * 8u, ctx->st[w]);
    }
}

MULK_PQ3_UNUSED static inline void mulk_keccak_once(
    size_t rate, uint8_t delim,
    const uint8_t* in, size_t inlen,
    uint8_t* out, size_t outlen
) {
    MulkShakeCtx ctx;
    mulk_keccak_init(&ctx, rate);
    if (in && inlen > 0u) mulk_keccak_absorb(&ctx, in, inlen);
    mulk_keccak_finalize(&ctx, delim);
    uint8_t blk[200];
    size_t off = 0u;
    while (off < outlen) {
        mulk_keccak_squeeze_block(&ctx, blk);
        size_t take = outlen - off;
        if (take > rate) take = rate;
        memcpy(out + off, blk, take);
        off += take;
    }
}

MULK_PQ3_UNUSED static inline void mulk_sha3_256(const uint8_t* in, size_t len, uint8_t out[32]) {
    mulk_keccak_once(136u, 0x06u, in, len, out, 32u);
}

MULK_PQ3_UNUSED static inline void mulk_sha3_512(const uint8_t* in, size_t len, uint8_t out[64]) {
    mulk_keccak_once(72u, 0x06u, in, len, out, 64u);
}

MULK_PQ3_UNUSED static inline void mulk_shake128(
    const uint8_t* in, size_t inlen, uint8_t* out, size_t outlen
) {
    mulk_keccak_once(168u, 0x1Fu, in, inlen, out, outlen);
}

MULK_PQ3_UNUSED static inline void mulk_shake256(
    const uint8_t* in, size_t inlen, uint8_t* out, size_t outlen
) {
    mulk_keccak_once(136u, 0x1Fu, in, inlen, out, outlen);
}

MULK_PQ3_UNUSED static inline const char* mulk_sha3_256_hex(const char* msg) {
    static char slots[8][72];
    static _Atomic uint32_t idx = 0;
    char* out = slots[atomic_fetch_add_explicit(&idx, 1u, memory_order_relaxed) & 7u];
    const uint8_t* data = (const uint8_t*)(msg ? msg : "");
    uint8_t dig[32];
    mulk_sha3_256(data, strlen((const char*)data), dig);
    static const char HEX[] = "0123456789abcdef";
    for (int i = 0; i < 32; ++i) {
        out[i * 2] = HEX[(dig[i] >> 4) & 0xFu];
        out[i * 2 + 1] = HEX[dig[i] & 0xFu];
    }
    out[64] = '\0';
    return out;
}

MULK_PQ3_UNUSED static inline bool mulk_fips202_kat_ok(void) {
    /* Official NIST FIPS 202 / ACVP short-message test vectors (full 32B/64B digests) */
    static const uint8_t KAT_SHA3_256_EMPTY[32] = {
        0xa7, 0xff, 0xc6, 0xf8, 0xbf, 0x1e, 0xd7, 0x66,
        0x51, 0xc1, 0x47, 0x56, 0xa0, 0x61, 0xd6, 0x62,
        0xf5, 0x80, 0xff, 0x4d, 0xe4, 0x3b, 0x49, 0xfa,
        0x82, 0xd8, 0x0a, 0x4b, 0x80, 0xf8, 0x43, 0x4a
    };
    static const uint8_t KAT_SHA3_256_ABC[32] = {
        0x3a, 0x98, 0x5d, 0xa7, 0x4f, 0xe2, 0x25, 0xb2,
        0x04, 0x5c, 0x17, 0x2d, 0x6b, 0xd3, 0x90, 0xbd,
        0x85, 0x5f, 0x08, 0x6e, 0x3e, 0x9d, 0x52, 0x5b,
        0x46, 0xbf, 0xe2, 0x45, 0x11, 0x43, 0x15, 0x32
    };
    static const uint8_t KAT_SHA3_512_EMPTY[64] = {
        0xa6, 0x9f, 0x73, 0xcc, 0xa2, 0x3a, 0x9a, 0xc5,
        0xc8, 0xb5, 0x67, 0xdc, 0x18, 0x5a, 0x75, 0x6e,
        0x97, 0xc9, 0x82, 0x16, 0x4f, 0xe2, 0x58, 0x59,
        0xe0, 0xd1, 0xdc, 0xc1, 0x47, 0x5c, 0x80, 0xa6,
        0x15, 0xb2, 0x12, 0x3a, 0xf1, 0xf5, 0xf9, 0x4c,
        0x11, 0xe3, 0xe9, 0x40, 0x2c, 0x3a, 0xc5, 0x58,
        0xf5, 0x00, 0x19, 0x9d, 0x95, 0xb6, 0xd3, 0xe3,
        0x01, 0x75, 0x85, 0x86, 0x28, 0x1d, 0xcd, 0x26
    };
    static const uint8_t KAT_SHA3_512_ABC[64] = {
        0xb7, 0x51, 0x85, 0x0b, 0x1a, 0x57, 0x16, 0x8a,
        0x56, 0x93, 0xcd, 0x92, 0x4b, 0x6b, 0x09, 0x6e,
        0x08, 0xf6, 0x21, 0x82, 0x74, 0x44, 0xf7, 0x0d,
        0x88, 0x4f, 0x5d, 0x02, 0x40, 0xd2, 0x71, 0x2e,
        0x10, 0xe1, 0x16, 0xe9, 0x19, 0x2a, 0xf3, 0xc9,
        0x1a, 0x7e, 0xc5, 0x76, 0x47, 0xe3, 0x93, 0x40,
        0x57, 0x34, 0x0b, 0x4c, 0xf4, 0x08, 0xd5, 0xa5,
        0x65, 0x92, 0xf8, 0x27, 0x4e, 0xec, 0x53, 0xf0
    };
    static const uint8_t KAT_SHAKE128_EMPTY[32] = {
        0x7f, 0x9c, 0x2b, 0xa4, 0xe8, 0x8f, 0x82, 0x7d,
        0x61, 0x60, 0x45, 0x50, 0x76, 0x05, 0x85, 0x3e,
        0xd7, 0x3b, 0x80, 0x93, 0xf6, 0xef, 0xbc, 0x88,
        0xeb, 0x1a, 0x6e, 0xac, 0xfa, 0x66, 0xef, 0x26
    };
    static const uint8_t KAT_SHAKE256_ABC[64] = {
        0x48, 0x33, 0x66, 0x60, 0x13, 0x60, 0xa8, 0x77,
        0x1c, 0x68, 0x63, 0x08, 0x0c, 0xc4, 0x11, 0x4d,
        0x8d, 0xb4, 0x45, 0x30, 0xf8, 0xf1, 0xe1, 0xee,
        0x4f, 0x94, 0xea, 0x37, 0xe7, 0x8b, 0x57, 0x39,
        0xd5, 0xa1, 0x5b, 0xef, 0x18, 0x6a, 0x53, 0x86,
        0xc7, 0x57, 0x44, 0xc0, 0x52, 0x7e, 0x1f, 0xaa,
        0x9f, 0x87, 0x26, 0xe4, 0x62, 0xa1, 0x2a, 0x4f,
        0xeb, 0x06, 0xbd, 0x88, 0x01, 0xe7, 0x51, 0xe4
    };
    uint8_t d1[32], d2[32], d3[64], d4[64], d5[32], d6[64];
    mulk_sha3_256((const uint8_t*)"", 0u, d1);
    mulk_sha3_256((const uint8_t*)"abc", 3u, d2);
    mulk_sha3_512((const uint8_t*)"", 0u, d3);
    mulk_sha3_512((const uint8_t*)"abc", 3u, d4);
    mulk_shake128((const uint8_t*)"", 0u, d5, 32u);
    mulk_shake256((const uint8_t*)"abc", 3u, d6, 64u);
    int diff = 0;
    for (int i = 0; i < 32; ++i) {
        diff |= (d1[i] ^ KAT_SHA3_256_EMPTY[i]) | (d2[i] ^ KAT_SHA3_256_ABC[i]) | (d5[i] ^ KAT_SHAKE128_EMPTY[i]);
    }
    for (int i = 0; i < 64; ++i) {
        diff |= (d3[i] ^ KAT_SHA3_512_EMPTY[i]) | (d4[i] ^ KAT_SHA3_512_ABC[i]) | (d6[i] ^ KAT_SHAKE256_ABC[i]);
    }
    return diff == 0;
}

/* ============================================================================
 * 2. NIST FIPS 203 ML-KEM-768 (k=3, n=256, q=3329, Constant-Time NTT + FO)
 * ============================================================================ */

#define MULK_MLKEM_N 256
#define MULK_MLKEM_Q 3329
#define MULK_MLKEM768_K 3
#define MULK_MLKEM768_EK_BYTES 1184
#define MULK_MLKEM768_DK_BYTES 2400
#define MULK_MLKEM768_CT_BYTES 1088
#define MULK_MLKEM768_SS_BYTES 32

typedef struct {
    int16_t coeffs[MULK_MLKEM_N];
} MulkMlKemPoly;

typedef struct {
    MulkMlKemPoly vec[MULK_MLKEM768_K];
} MulkMlKemPolyVec;

static const int16_t MULK_MLKEM_ZETAS[128] = {
    -1044, -758, -359, -1517, 1493, 1422, 287, 202, -171, 622, 1577, 182, 962, -1202, -1474, 1468,
    573, -1325, 264, 383, -829, 1458, -1602, -130, -681, 1017, 732, 608, -1542, 411, -205, -1571,
    1223, 652, -552, 1015, -1293, 1491, -282, -1544, 516, -8, -320, -666, -1618, -1162, 126, 1469,
    -853, -90, -271, 830, 107, -1421, -247, -951, -398, 961, -1508, -725, 448, -1065, 677, -1275,
    -1103, 430, 555, 843, -1251, 871, 1550, 105, 422, 587, 177, -235, -291, -460, 1574, 1653,
    -246, 778, 1159, -147, -777, 1483, -602, 1119, -1590, 644, -872, 349, 418, 329, -156, -75,
    817, 1097, 603, 610, 1322, -1285, -1465, 384, -1215, -136, 1218, -1335, -874, 220, -1187, -1659,
    -1185, -1530, -1278, 794, -1510, -854, -870, 478, -108, -308, 996, 991, 958, -1460, 1522, 1628
};

MULK_PQ3_UNUSED static inline int16_t mulk_mlkem_mont_reduce(int32_t a) {
    /* QINV = -3327 (3329 * (-3327) == 1 mod 2^16) */
    int16_t t = (int16_t)((int32_t)(int16_t)a * (-3327));
    return (int16_t)((a - (int32_t)t * MULK_MLKEM_Q) >> 16);
}

MULK_PQ3_UNUSED static inline int16_t mulk_mlkem_barrett_reduce(int16_t a) {
    const int16_t v = ((1 << 26) + MULK_MLKEM_Q / 2) / MULK_MLKEM_Q; /* 20159 */
    int16_t t = (int16_t)(((int32_t)v * a + (1 << 25)) >> 26);
    return (int16_t)(a - t * MULK_MLKEM_Q);
}

MULK_PQ3_UNUSED static inline int16_t mulk_mlkem_fqmul(int16_t a, int16_t b) {
    return mulk_mlkem_mont_reduce((int32_t)a * (int32_t)b);
}

/* Constant-time canonicalize into [0, q) */
MULK_PQ3_UNUSED static inline int16_t mulk_mlkem_csubq(int16_t a) {
    a -= MULK_MLKEM_Q;
    a += (int16_t)((a >> 15) & MULK_MLKEM_Q);
    return a;
}

MULK_PQ3_UNUSED static inline void mulk_mlkem_poly_reduce(MulkMlKemPoly* r) {
    for (int i = 0; i < MULK_MLKEM_N; ++i) {
        r->coeffs[i] = mulk_mlkem_barrett_reduce(r->coeffs[i]);
    }
}

MULK_PQ3_UNUSED static inline void mulk_mlkem_ntt(MulkMlKemPoly* r) {
    int k = 1;
    for (int len = 128; len >= 2; len >>= 1) {
        for (int start = 0; start < 256; start += 2 * len) {
            int16_t zeta = MULK_MLKEM_ZETAS[k++];
            for (int j = start; j < start + len; ++j) {
                int16_t t = mulk_mlkem_fqmul(zeta, r->coeffs[j + len]);
                r->coeffs[j + len] = r->coeffs[j] - t;
                r->coeffs[j] = r->coeffs[j] + t;
            }
        }
    }
    mulk_mlkem_poly_reduce(r);
}

MULK_PQ3_UNUSED static inline void mulk_mlkem_invntt(MulkMlKemPoly* r) {
    int k = 127;
    for (int len = 2; len <= 128; len <<= 1) {
        for (int start = 0; start < 256; start += 2 * len) {
            int16_t zeta = MULK_MLKEM_ZETAS[k--];
            for (int j = start; j < start + len; ++j) {
                int16_t t = r->coeffs[j];
                r->coeffs[j] = mulk_mlkem_barrett_reduce((int16_t)(t + r->coeffs[j + len]));
                r->coeffs[j + len] = r->coeffs[j + len] - t;
                r->coeffs[j + len] = mulk_mlkem_fqmul(zeta, r->coeffs[j + len]);
            }
        }
    }
    for (int i = 0; i < 256; ++i) {
        r->coeffs[i] = mulk_mlkem_fqmul(r->coeffs[i], 1441);
    }
}

MULK_PQ3_UNUSED static inline void mulk_mlkem_basemul(
    int16_t r[2], const int16_t a[2], const int16_t b[2], int16_t zeta
) {
    r[0] = mulk_mlkem_fqmul(a[1], b[1]);
    r[0] = mulk_mlkem_fqmul(r[0], zeta);
    r[0] = (int16_t)(r[0] + mulk_mlkem_fqmul(a[0], b[0]));
    r[1] = (int16_t)(mulk_mlkem_fqmul(a[0], b[1]) + mulk_mlkem_fqmul(a[1], b[0]));
}

MULK_PQ3_UNUSED static inline void mulk_mlkem_poly_basemul_mont(
    MulkMlKemPoly* r, const MulkMlKemPoly* a, const MulkMlKemPoly* b
) {
    for (int i = 0; i < 64; ++i) {
        int16_t z = MULK_MLKEM_ZETAS[64 + i];
        mulk_mlkem_basemul(&r->coeffs[4 * i], &a->coeffs[4 * i], &b->coeffs[4 * i], z);
        mulk_mlkem_basemul(&r->coeffs[4 * i + 2], &a->coeffs[4 * i + 2], &b->coeffs[4 * i + 2], (int16_t)-z);
    }
}

MULK_PQ3_UNUSED static inline void mulk_mlkem_poly_tomont(MulkMlKemPoly* r) {
    const int16_t f = (1ULL << 32) % MULK_MLKEM_Q; /* 1353 */
    for (int i = 0; i < MULK_MLKEM_N; ++i) {
        r->coeffs[i] = mulk_mlkem_mont_reduce((int32_t)r->coeffs[i] * f);
    }
}

MULK_PQ3_UNUSED static inline void mulk_mlkem_poly_add(
    MulkMlKemPoly* r, const MulkMlKemPoly* a, const MulkMlKemPoly* b
) {
    for (int i = 0; i < MULK_MLKEM_N; ++i) r->coeffs[i] = (int16_t)(a->coeffs[i] + b->coeffs[i]);
}

MULK_PQ3_UNUSED static inline void mulk_mlkem_poly_sub(
    MulkMlKemPoly* r, const MulkMlKemPoly* a, const MulkMlKemPoly* b
) {
    for (int i = 0; i < MULK_MLKEM_N; ++i) r->coeffs[i] = (int16_t)(a->coeffs[i] - b->coeffs[i]);
}

MULK_PQ3_UNUSED static inline void mulk_mlkem_polyvec_pointwise_acc(
    MulkMlKemPoly* r, const MulkMlKemPolyVec* a, const MulkMlKemPolyVec* b
) {
    MulkMlKemPoly t;
    mulk_mlkem_poly_basemul_mont(r, &a->vec[0], &b->vec[0]);
    for (int i = 1; i < MULK_MLKEM768_K; ++i) {
        mulk_mlkem_poly_basemul_mont(&t, &a->vec[i], &b->vec[i]);
        mulk_mlkem_poly_add(r, r, &t);
    }
    mulk_mlkem_poly_reduce(r);
}

MULK_PQ3_UNUSED static inline void mulk_mlkem_sample_ntt(
    MulkMlKemPoly* a, const uint8_t rho[32], uint8_t j, uint8_t i
) {
    uint8_t seed[34];
    memcpy(seed, rho, 32u);
    seed[32] = j;
    seed[33] = i;
    MulkShakeCtx ctx;
    mulk_keccak_init(&ctx, 168u);
    mulk_keccak_absorb(&ctx, seed, 34u);
    mulk_keccak_finalize(&ctx, 0x1Fu);
    int ctr = 0;
    uint8_t buf[168];
    while (ctr < MULK_MLKEM_N) {
        mulk_keccak_squeeze_block(&ctx, buf);
        for (int pos = 0; pos + 3 <= 168 && ctr < MULK_MLKEM_N; pos += 3) {
            uint16_t d1 = (uint16_t)buf[pos] | (((uint16_t)buf[pos + 1] & 0x0Fu) << 8);
            uint16_t d2 = ((uint16_t)buf[pos + 1] >> 4) | ((uint16_t)buf[pos + 2] << 4);
            if (d1 < MULK_MLKEM_Q) a->coeffs[ctr++] = (int16_t)d1;
            if (d2 < MULK_MLKEM_Q && ctr < MULK_MLKEM_N) a->coeffs[ctr++] = (int16_t)d2;
        }
    }
}

MULK_PQ3_UNUSED static inline void mulk_mlkem_sample_cbd2(
    MulkMlKemPoly* r, const uint8_t sigma[32], uint8_t nonce
) {
    uint8_t in[33];
    memcpy(in, sigma, 32u);
    in[32] = nonce;
    uint8_t buf[128];
    mulk_shake256(in, 33u, buf, 128u);
    for (int i = 0; i < 32; ++i) {
        uint32_t t = (uint32_t)buf[4 * i]
                   | ((uint32_t)buf[4 * i + 1] << 8)
                   | ((uint32_t)buf[4 * i + 2] << 16)
                   | ((uint32_t)buf[4 * i + 3] << 24);
        uint32_t d = (t & 0x55555555u) + ((t >> 1) & 0x55555555u);
        for (int j = 0; j < 8; ++j) {
            int16_t a = (int16_t)((d >> (4 * j)) & 0x3u);
            int16_t b = (int16_t)((d >> (4 * j + 2)) & 0x3u);
            r->coeffs[8 * i + j] = (int16_t)(a - b);
        }
    }
}

MULK_PQ3_UNUSED static inline int16_t mulk_mlkem_canon_u16(int16_t c) {
    int16_t t = mulk_mlkem_barrett_reduce(c);
    t = (int16_t)(t + ((t >> 15) & MULK_MLKEM_Q));
    t = mulk_mlkem_csubq(t);
    t = (int16_t)(t + ((t >> 15) & MULK_MLKEM_Q));
    return t;
}

MULK_PQ3_UNUSED static inline void mulk_mlkem_poly_tobytes(uint8_t r[384], const MulkMlKemPoly* a) {
    for (int i = 0; i < 128; ++i) {
        uint16_t t0 = (uint16_t)mulk_mlkem_canon_u16(a->coeffs[2 * i]);
        uint16_t t1 = (uint16_t)mulk_mlkem_canon_u16(a->coeffs[2 * i + 1]);
        r[3 * i] = (uint8_t)(t0 & 0xFFu);
        r[3 * i + 1] = (uint8_t)((t0 >> 8) | ((t1 & 0x0Fu) << 4));
        r[3 * i + 2] = (uint8_t)(t1 >> 4);
    }
}

MULK_PQ3_UNUSED static inline int mulk_mlkem_poly_frombytes_checked(
    MulkMlKemPoly* r, const uint8_t a[384], int check_range
) {
    for (int i = 0; i < 128; ++i) {
        uint16_t c0 = (uint16_t)a[3 * i] | (((uint16_t)a[3 * i + 1] & 0x0Fu) << 8);
        uint16_t c1 = ((uint16_t)a[3 * i + 1] >> 4) | ((uint16_t)a[3 * i + 2] << 4);
        if (check_range && (c0 >= MULK_MLKEM_Q || c1 >= MULK_MLKEM_Q)) return -1;
        r->coeffs[2 * i] = (int16_t)c0;
        r->coeffs[2 * i + 1] = (int16_t)c1;
    }
    return 0;
}

MULK_PQ3_UNUSED static inline void mulk_mlkem_poly_to_msg(uint8_t msg[32], const MulkMlKemPoly* a) {
    for (int i = 0; i < 32; ++i) {
        msg[i] = 0u;
        for (int j = 0; j < 8; ++j) {
            uint16_t t = (uint16_t)mulk_mlkem_canon_u16(a->coeffs[8 * i + j]);
            uint32_t d = (uint32_t)t << 1;
            d += 1665u;
            d *= 80635u;
            d >>= 28;
            msg[i] |= (uint8_t)((d & 1u) << j);
        }
    }
}

MULK_PQ3_UNUSED static inline void mulk_mlkem_poly_from_msg(MulkMlKemPoly* r, const uint8_t msg[32]) {
    for (int i = 0; i < 32; ++i) {
        for (int j = 0; j < 8; ++j) {
            int16_t mask = (int16_t)(-((int16_t)((msg[i] >> j) & 1u)));
            r->coeffs[8 * i + j] = (int16_t)(mask & ((MULK_MLKEM_Q + 1) / 2));
        }
    }
}

MULK_PQ3_UNUSED static inline void mulk_mlkem_poly_compress4(uint8_t r[128], const MulkMlKemPoly* a) {
    for (int i = 0; i < 128; ++i) {
        uint8_t t[2];
        for (int j = 0; j < 2; ++j) {
            uint16_t u = (uint16_t)mulk_mlkem_canon_u16(a->coeffs[2 * i + j]);
            uint32_t d = ((uint32_t)u << 4) + 1665u;
            d *= 80635u;
            d >>= 28;
            t[j] = (uint8_t)(d & 0xFu);
        }
        r[i] = (uint8_t)(t[0] | (t[1] << 4));
    }
}

MULK_PQ3_UNUSED static inline void mulk_mlkem_poly_decompress4(MulkMlKemPoly* r, const uint8_t a[128]) {
    for (int i = 0; i < 128; ++i) {
        r->coeffs[2 * i] = (int16_t)((((uint32_t)(a[i] & 0xFu) * MULK_MLKEM_Q) + 8u) >> 4);
        r->coeffs[2 * i + 1] = (int16_t)((((uint32_t)(a[i] >> 4) * MULK_MLKEM_Q) + 8u) >> 4);
    }
}

MULK_PQ3_UNUSED static inline void mulk_mlkem_polyvec_compress10(
    uint8_t r[3 * 320], const MulkMlKemPolyVec* a
) {
    for (int i = 0; i < MULK_MLKEM768_K; ++i) {
        uint8_t* p = r + i * 320;
        for (int j = 0; j < 64; ++j) {
            uint16_t t[4];
            for (int l = 0; l < 4; ++l) {
                uint16_t u = (uint16_t)mulk_mlkem_canon_u16(a->vec[i].coeffs[4 * j + l]);
                uint64_t d = ((uint64_t)u << 10) + 1665ULL;
                d *= 1290167ULL;
                d >>= 32;
                t[l] = (uint16_t)(d & 0x3FFu);
            }
            p[5 * j + 0] = (uint8_t)(t[0] & 0xFFu);
            p[5 * j + 1] = (uint8_t)((t[0] >> 8) | ((t[1] & 0x3Fu) << 2));
            p[5 * j + 2] = (uint8_t)((t[1] >> 6) | ((t[2] & 0x0Fu) << 4));
            p[5 * j + 3] = (uint8_t)((t[2] >> 4) | ((t[3] & 0x03u) << 6));
            p[5 * j + 4] = (uint8_t)(t[3] >> 2);
        }
    }
}

MULK_PQ3_UNUSED static inline void mulk_mlkem_polyvec_decompress10(
    MulkMlKemPolyVec* r, const uint8_t a[3 * 320]
) {
    for (int i = 0; i < MULK_MLKEM768_K; ++i) {
        const uint8_t* p = a + i * 320;
        for (int j = 0; j < 64; ++j) {
            uint16_t t0 = (uint16_t)p[5 * j + 0] | (((uint16_t)p[5 * j + 1] & 0x03u) << 8);
            uint16_t t1 = ((uint16_t)p[5 * j + 1] >> 2) | (((uint16_t)p[5 * j + 2] & 0x0Fu) << 6);
            uint16_t t2 = ((uint16_t)p[5 * j + 2] >> 4) | (((uint16_t)p[5 * j + 3] & 0x3Fu) << 4);
            uint16_t t3 = ((uint16_t)p[5 * j + 3] >> 6) | ((uint16_t)p[5 * j + 4] << 2);
            r->vec[i].coeffs[4 * j + 0] = (int16_t)(((uint32_t)t0 * MULK_MLKEM_Q + 512u) >> 10);
            r->vec[i].coeffs[4 * j + 1] = (int16_t)(((uint32_t)t1 * MULK_MLKEM_Q + 512u) >> 10);
            r->vec[i].coeffs[4 * j + 2] = (int16_t)(((uint32_t)t2 * MULK_MLKEM_Q + 512u) >> 10);
            r->vec[i].coeffs[4 * j + 3] = (int16_t)(((uint32_t)t3 * MULK_MLKEM_Q + 512u) >> 10);
        }
    }
}

/* FIPS 203 Algorithm 13 / 16: Deterministic ML-KEM-768 KeyGen from seeds (d, z) */
MULK_PQ3_UNUSED static inline int mulk_mlkem768_keygen(
    const uint8_t d[32],
    const uint8_t z[32],
    uint8_t ek[MULK_MLKEM768_EK_BYTES],
    uint8_t dk[MULK_MLKEM768_DK_BYTES]
) {
    uint8_t g_in[33], g_out[64];
    memcpy(g_in, d, 32u);
    g_in[32] = MULK_MLKEM768_K;
    mulk_sha3_512(g_in, 33u, g_out);
    const uint8_t* rho = g_out;
    const uint8_t* sigma = g_out + 32;

    MulkMlKemPolyVec a_mat[MULK_MLKEM768_K];
    for (int i = 0; i < MULK_MLKEM768_K; ++i) {
        for (int j = 0; j < MULK_MLKEM768_K; ++j) {
            mulk_mlkem_sample_ntt(&a_mat[i].vec[j], rho, (uint8_t)j, (uint8_t)i);
        }
    }

    MulkMlKemPolyVec s, e, t;
    uint8_t nonce = 0;
    for (int i = 0; i < MULK_MLKEM768_K; ++i) mulk_mlkem_sample_cbd2(&s.vec[i], sigma, nonce++);
    for (int i = 0; i < MULK_MLKEM768_K; ++i) mulk_mlkem_sample_cbd2(&e.vec[i], sigma, nonce++);
    for (int i = 0; i < MULK_MLKEM768_K; ++i) {
        mulk_mlkem_ntt(&s.vec[i]);
        mulk_mlkem_ntt(&e.vec[i]);
    }
    for (int i = 0; i < MULK_MLKEM768_K; ++i) {
        mulk_mlkem_polyvec_pointwise_acc(&t.vec[i], &a_mat[i], &s);
        mulk_mlkem_poly_tomont(&t.vec[i]);
        mulk_mlkem_poly_add(&t.vec[i], &t.vec[i], &e.vec[i]);
        mulk_mlkem_poly_reduce(&t.vec[i]);
    }

    for (int i = 0; i < MULK_MLKEM768_K; ++i) {
        mulk_mlkem_poly_tobytes(ek + i * 384, &t.vec[i]);
        mulk_mlkem_poly_tobytes(dk + i * 384, &s.vec[i]);
    }
    memcpy(ek + 3 * 384, rho, 32u);
    memcpy(dk + 3 * 384, ek, MULK_MLKEM768_EK_BYTES);
    mulk_sha3_256(ek, MULK_MLKEM768_EK_BYTES, dk + 3 * 384 + MULK_MLKEM768_EK_BYTES);
    memcpy(dk + 3 * 384 + MULK_MLKEM768_EK_BYTES + 32, z, 32u);
    return 0;
}

static inline void mulk_mlkem768_indcpa_enc(
    const uint8_t m[32],
    const uint8_t ek[MULK_MLKEM768_EK_BYTES],
    const uint8_t coins[32],
    uint8_t ct[MULK_MLKEM768_CT_BYTES]
) {
    MulkMlKemPolyVec t_hat;
    for (int i = 0; i < MULK_MLKEM768_K; ++i) {
        (void)mulk_mlkem_poly_frombytes_checked(&t_hat.vec[i], ek + i * 384, 0);
    }
    const uint8_t* rho = ek + 3 * 384;
    MulkMlKemPolyVec at[MULK_MLKEM768_K];
    for (int i = 0; i < MULK_MLKEM768_K; ++i) {
        for (int j = 0; j < MULK_MLKEM768_K; ++j) {
            mulk_mlkem_sample_ntt(&at[i].vec[j], rho, (uint8_t)i, (uint8_t)j);
        }
    }
    MulkMlKemPolyVec r, e1, u;
    MulkMlKemPoly e2, v, kpoly;
    uint8_t nonce = 0;
    for (int i = 0; i < MULK_MLKEM768_K; ++i) mulk_mlkem_sample_cbd2(&r.vec[i], coins, nonce++);
    for (int i = 0; i < MULK_MLKEM768_K; ++i) mulk_mlkem_sample_cbd2(&e1.vec[i], coins, nonce++);
    mulk_mlkem_sample_cbd2(&e2, coins, nonce++);
    for (int i = 0; i < MULK_MLKEM768_K; ++i) mulk_mlkem_ntt(&r.vec[i]);

    for (int i = 0; i < MULK_MLKEM768_K; ++i) {
        mulk_mlkem_polyvec_pointwise_acc(&u.vec[i], &at[i], &r);
        mulk_mlkem_invntt(&u.vec[i]);
        mulk_mlkem_poly_add(&u.vec[i], &u.vec[i], &e1.vec[i]);
        mulk_mlkem_poly_reduce(&u.vec[i]);
    }
    mulk_mlkem_polyvec_pointwise_acc(&v, &t_hat, &r);
    mulk_mlkem_invntt(&v);
    mulk_mlkem_poly_from_msg(&kpoly, m);
    mulk_mlkem_poly_add(&v, &v, &e2);
    mulk_mlkem_poly_add(&v, &v, &kpoly);
    mulk_mlkem_poly_reduce(&v);

    mulk_mlkem_polyvec_compress10(ct, &u);
    mulk_mlkem_poly_compress4(ct + 3 * 320, &v);
}

/* FIPS 203 Encaps with explicit EK modulus validation and FO G(m || H(ek)) */
MULK_PQ3_UNUSED static inline int mulk_mlkem768_encaps(
    const uint8_t ek[MULK_MLKEM768_EK_BYTES],
    const uint8_t m[32],
    uint8_t ct[MULK_MLKEM768_CT_BYTES],
    uint8_t ss[MULK_MLKEM768_SS_BYTES]
) {
    MulkMlKemPoly chk;
    for (int i = 0; i < MULK_MLKEM768_K; ++i) {
        if (mulk_mlkem_poly_frombytes_checked(&chk, ek + i * 384, 1) != 0) return -1;
    }
    uint8_t buf[64], kr[64];
    memcpy(buf, m, 32u);
    mulk_sha3_256(ek, MULK_MLKEM768_EK_BYTES, buf + 32);
    mulk_sha3_512(buf, 64u, kr);
    mulk_mlkem768_indcpa_enc(m, ek, kr + 32, ct);
    memcpy(ss, kr, 32u);
    mulk_pq_zeroize(buf, sizeof(buf));
    mulk_pq_zeroize(kr, sizeof(kr));
    return 0;
}

/* FIPS 203 Decaps with constant-time ciphertext verification & implicit rejection */
MULK_PQ3_UNUSED static inline int mulk_mlkem768_decaps(
    const uint8_t dk[MULK_MLKEM768_DK_BYTES],
    const uint8_t ct[MULK_MLKEM768_CT_BYTES],
    uint8_t ss[MULK_MLKEM768_SS_BYTES]
) {
    const uint8_t* ek = dk + 3 * 384;
    const uint8_t* h_ek = ek + MULK_MLKEM768_EK_BYTES;
    const uint8_t* z = h_ek + 32;

    MulkMlKemPolyVec s_hat, u;
    MulkMlKemPoly v, mp, acc;
    for (int i = 0; i < MULK_MLKEM768_K; ++i) {
        (void)mulk_mlkem_poly_frombytes_checked(&s_hat.vec[i], dk + i * 384, 0);
    }
    mulk_mlkem_polyvec_decompress10(&u, ct);
    mulk_mlkem_poly_decompress4(&v, ct + 3 * 320);
    for (int i = 0; i < MULK_MLKEM768_K; ++i) mulk_mlkem_ntt(&u.vec[i]);
    mulk_mlkem_polyvec_pointwise_acc(&acc, &s_hat, &u);
    mulk_mlkem_invntt(&acc);
    mulk_mlkem_poly_sub(&mp, &v, &acc);
    mulk_mlkem_poly_reduce(&mp);

    uint8_t m_prime[32], buf[64], kr_prime[64], ct_cmp[MULK_MLKEM768_CT_BYTES];
    mulk_mlkem_poly_to_msg(m_prime, &mp);
    memcpy(buf, m_prime, 32u);
    memcpy(buf + 32, h_ek, 32u);
    mulk_sha3_512(buf, 64u, kr_prime);
    mulk_mlkem768_indcpa_enc(m_prime, ek, kr_prime + 32, ct_cmp);

    uint8_t diff = 0u;
    for (size_t i = 0; i < (size_t)MULK_MLKEM768_CT_BYTES; ++i) {
        diff |= (uint8_t)(ct[i] ^ ct_cmp[i]);
    }
    /* Constant-time fail flag: 0xFF if mismatch, 0x00 if match */
    uint8_t fail = (uint8_t)(0u - (uint32_t)((diff | (uint8_t)(0u - diff)) >> 7));

    uint8_t rej_in[32 + MULK_MLKEM768_CT_BYTES], k_rej[32];
    memcpy(rej_in, z, 32u);
    memcpy(rej_in + 32, ct, MULK_MLKEM768_CT_BYTES);
    mulk_shake256(rej_in, sizeof(rej_in), k_rej, 32u);

    for (int i = 0; i < 32; ++i) {
        ss[i] = (uint8_t)((kr_prime[i] & (uint8_t)(~fail)) | (k_rej[i] & fail));
    }
    mulk_pq_zeroize(m_prime, sizeof(m_prime));
    mulk_pq_zeroize(buf, sizeof(buf));
    mulk_pq_zeroize(kr_prime, sizeof(kr_prime));
    mulk_pq_zeroize(k_rej, sizeof(k_rej));
    mulk_pq_zeroize(rej_in, sizeof(rej_in));
    return 0;
}

MULK_PQ3_UNUSED static inline bool mulk_mlkem768_roundtrip_selftest(void) {
    if (!mulk_fips202_kat_ok()) return false;
    uint8_t d[32], z[32], m[32];
    for (int i = 0; i < 32; ++i) {
        d[i] = (uint8_t)(0x10 + i);
        z[i] = (uint8_t)(0x50 + i);
        m[i] = (uint8_t)(0x90 + i);
    }
    uint8_t ek[MULK_MLKEM768_EK_BYTES], dk[MULK_MLKEM768_DK_BYTES];
    uint8_t ct[MULK_MLKEM768_CT_BYTES], ss_enc[32], ss_dec[32], ss_bad[32];
    if (mulk_mlkem768_keygen(d, z, ek, dk) != 0) return false;
    if (mulk_mlkem768_encaps(ek, m, ct, ss_enc) != 0) return false;
    if (mulk_mlkem768_decaps(dk, ct, ss_dec) != 0) return false;

    int match_diff = 0;
    for (int i = 0; i < 32; ++i) match_diff |= (ss_enc[i] ^ ss_dec[i]);
    if (match_diff != 0) return false;

    /* Tamper 1 bit of ciphertext -> implicit rejection must return pseudorandom K_rej != ss_enc */
    ct[17] ^= 0x01u;
    if (mulk_mlkem768_decaps(dk, ct, ss_bad) != 0) return false;
    int bad_diff = 0;
    for (int i = 0; i < 32; ++i) bad_diff |= (ss_enc[i] ^ ss_bad[i]);
    return bad_diff != 0;
}

/* Secret-tainted ML-KEM-768 shared secret fold from deterministic seeds */
MULK_PQ3_UNUSED static inline uint64_t mulk_mlkem768_derive_shared_u64(
    uint64_t key_seed, uint64_t msg_seed
) {
    uint8_t d[32], z[32], m[32];
    for (int i = 0; i < 32; ++i) {
        d[i] = (uint8_t)((key_seed >> ((i & 7) * 8)) ^ (uint64_t)(i * 11u));
        z[i] = (uint8_t)(d[i] ^ 0xA5u);
        m[i] = (uint8_t)((msg_seed >> ((i & 7) * 8)) ^ (uint64_t)(i * 23u));
    }
    uint8_t ek[MULK_MLKEM768_EK_BYTES], dk[MULK_MLKEM768_DK_BYTES];
    uint8_t ct[MULK_MLKEM768_CT_BYTES], ss_enc[32], ss_dec[32];
    if (mulk_mlkem768_keygen(d, z, ek, dk) != 0) return 0ULL;
    if (mulk_mlkem768_encaps(ek, m, ct, ss_enc) != 0) return 0ULL;
    if (mulk_mlkem768_decaps(dk, ct, ss_dec) != 0) return 0ULL;
    uint64_t acc = 0ULL;
    for (int i = 0; i < 8; ++i) acc |= ((uint64_t)ss_dec[i]) << (i * 8);
    return acc;
}

MULK_PQ3_UNUSED static inline int mulk_fips_os_entropy(uint8_t* out, size_t n) {
    if (!out || n == 0u) return 0;
#if defined(__APPLE__) || defined(__FreeBSD__) || defined(__OpenBSD__) || defined(__NetBSD__)
    arc4random_buf(out, n);
    return 0;
#elif defined(__linux__)
    size_t off = 0;
    while (off < n) {
        ssize_t r = getrandom(out + off, n - off, 0);
        if (r > 0) {
            off += (size_t)r;
            continue;
        }
        break;
    }
    if (off == n) return 0;
    FILE* f = fopen("/dev/urandom", "rb");
    if (!f) return -1;
    size_t rd = fread(out, 1u, n, f);
    fclose(f);
    return rd == n ? 0 : -1;
#elif defined(_WIN32)
    typedef long (WINAPI *MulkFipsBCryptFn)(void*, unsigned char*, unsigned long, unsigned long);
    HMODULE h_bc = LoadLibraryA("bcrypt.dll");
    if (h_bc) {
        MulkFipsBCryptFn bc_fn = (MulkFipsBCryptFn)(void*)(uintptr_t)GetProcAddress(h_bc, "BCryptGenRandom");
        long st = bc_fn ? bc_fn(NULL, out, (unsigned long)n, 0x00000002u) : -1;
        FreeLibrary(h_bc);
        if (st >= 0) return 0;
    }
    return -1;
#elif defined(_POSIX_VERSION)
    FILE* f = fopen("/dev/urandom", "rb");
    if (!f) return -1;
    size_t rd = fread(out, 1u, n, f);
    fclose(f);
    return rd == n ? 0 : -1;
#elif defined(MULK_HAL_BOOT_NONCE_HOOK)
    MULK_HAL_BOOT_NONCE_HOOK(out, n);
    return 0;
#else
    memset(out, 0, n);
    return -1;
#endif
}

typedef struct {
    uint8_t ek[MULK_MLKEM768_EK_BYTES];
    uint8_t dk[MULK_MLKEM768_DK_BYTES];
    uint8_t ct[MULK_MLKEM768_CT_BYTES];
    uint8_t ss[MULK_MLKEM768_SS_BYTES];
} MulkMlKem768Tls;

MULK_PQ3_UNUSED static _Thread_local MulkMlKem768Tls mulk_mlkem768_tls = {{0}, {0}, {0}, {0}};

MULK_PQ3_UNUSED static inline int64_t mulk_mlkem768_tls_keygen(void) {
    uint8_t d[32], z[32];
    if (mulk_fips_os_entropy(d, sizeof(d)) != 0 || mulk_fips_os_entropy(z, sizeof(z)) != 0) {
        mulk_pq_zeroize(d, sizeof(d));
        mulk_pq_zeroize(z, sizeof(z));
        return -1;
    }
    int rc = mulk_mlkem768_keygen(d, z, mulk_mlkem768_tls.ek, mulk_mlkem768_tls.dk);
    mulk_pq_zeroize(d, sizeof(d));
    mulk_pq_zeroize(z, sizeof(z));
    return rc == 0 ? 0 : -1;
}

MULK_PQ3_UNUSED static inline int64_t mulk_mlkem768_tls_encaps_bytes(MulkBytes ek) {
    if (!ek.data || ek.len != MULK_MLKEM768_EK_BYTES) return -1;
    uint8_t m[32];
    if (mulk_fips_os_entropy(m, sizeof(m)) != 0) {
        mulk_pq_zeroize(m, sizeof(m));
        return -1;
    }
    int rc = mulk_mlkem768_encaps(ek.data, m, mulk_mlkem768_tls.ct, mulk_mlkem768_tls.ss);
    mulk_pq_zeroize(m, sizeof(m));
    return rc == 0 ? 0 : -1;
}

MULK_PQ3_UNUSED static inline int64_t mulk_mlkem768_tls_decaps_bytes(MulkBytes dk, MulkBytes ct) {
    if (!dk.data || dk.len != MULK_MLKEM768_DK_BYTES || !ct.data || ct.len != MULK_MLKEM768_CT_BYTES) {
        return -1;
    }
    int rc = mulk_mlkem768_decaps(dk.data, ct.data, mulk_mlkem768_tls.ss);
    return rc == 0 ? 0 : -1;
}

MULK_PQ3_UNUSED static inline int64_t mulk_mlkem768_tls_read_ek(int64_t idx) {
    if (idx < 0 || idx >= MULK_MLKEM768_EK_BYTES) return 0;
    return (int64_t)mulk_mlkem768_tls.ek[idx];
}

MULK_PQ3_UNUSED static inline int64_t mulk_mlkem768_tls_read_dk(int64_t idx) {
    if (idx < 0 || idx >= MULK_MLKEM768_DK_BYTES) return 0;
    return (int64_t)mulk_mlkem768_tls.dk[idx];
}

MULK_PQ3_UNUSED static inline int64_t mulk_mlkem768_tls_read_ct(int64_t idx) {
    if (idx < 0 || idx >= MULK_MLKEM768_CT_BYTES) return 0;
    return (int64_t)mulk_mlkem768_tls.ct[idx];
}

MULK_PQ3_UNUSED static inline int64_t mulk_mlkem768_tls_read_ss(int64_t idx) {
    if (idx < 0 || idx >= MULK_MLKEM768_SS_BYTES) return 0;
    return (int64_t)mulk_mlkem768_tls.ss[idx];
}

MULK_PQ3_UNUSED static inline void mulk_mlkem768_tls_wipe(void) {
    mulk_pq_zeroize(&mulk_mlkem768_tls, sizeof(mulk_mlkem768_tls));
}

MULK_PQ3_UNUSED static inline bool mulk_pq_bytes_ct_eq(MulkBytes a, MulkBytes b) {
    if (a.len < 0 || b.len < 0) return false;
    uint8_t diff = (a.len == b.len) ? 0u : 1u;
    int64_t n = (a.len < b.len) ? a.len : b.len;
    for (int64_t i = 0; i < n; ++i) {
        uint8_t ab = a.data ? a.data[i] : 0u;
        uint8_t bb = b.data ? b.data[i] : 0u;
        diff |= (uint8_t)(ab ^ bb);
    }
    return diff == 0u;
}

#endif // MULK_FIPS203_RT_H
