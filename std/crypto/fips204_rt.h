// std/crypto/fips204_rt.h
// @mulk-wcet-ns: 4500
// Zero-heap, constant-time ISO C17 NIST FIPS 204 ML-DSA-65 (Dilithium3) signature implementation
// (q=8380417, n=256, k=6, l=5, eta=4, tau=49, gamma1=2^19, gamma2=(q-1)/32, omega=55).
#ifndef MULK_FIPS204_RT_H
#define MULK_FIPS204_RT_H

#include "std/crypto/fips203_rt.h"

#if defined(__GNUC__) || defined(__clang__)
#define MULK_PQ4_UNUSED __attribute__((unused))
#else
#define MULK_PQ4_UNUSED
#endif

#define MULK_MLDSA_N 256
#define MULK_MLDSA_Q 8380417
#define MULK_MLDSA_QINV 58728449
#define MULK_MLDSA_D 13
#define MULK_MLDSA65_K 6
#define MULK_MLDSA65_L 5
#define MULK_MLDSA65_ETA 4
#define MULK_MLDSA65_TAU 49
#define MULK_MLDSA65_BETA 196
#define MULK_MLDSA65_GAMMA1 (1 << 19)
#define MULK_MLDSA65_GAMMA2 ((MULK_MLDSA_Q - 1) / 32)
#define MULK_MLDSA65_OMEGA 55
#define MULK_MLDSA65_CTILDE_BYTES 48
#define MULK_MLDSA65_PK_BYTES 1952
#define MULK_MLDSA65_SK_BYTES 4032
#define MULK_MLDSA65_SIG_BYTES 3309

typedef struct {
    int32_t coeffs[MULK_MLDSA_N];
} MulkMldsaPoly;

static const int32_t MULK_MLDSA_ZETAS[256] = {
    0, 25847, -2608894, -518909, 237124, -777960, -876248, 466468,
    1826347, 2353451, -359251, -2091905, 3119733, -2884855, 3111497, 2680103,
    2725464, 1024112, -1079900, 3585928, -549488, -1119584, 2619752, -2108549,
    -2118186, -3859737, -1399561, -3277672, 1757237, -19422, 4010497, 280005,
    2706023, 95776, 3077325, 3530437, -1661693, -3592148, -2537516, 3915439,
    -3861115, -3043716, 3574422, -2867647, 3539968, -300467, 2348700, -539299,
    -1699267, -1643818, 3505694, -3821735, 3507263, -2140649, -1600420, 3699596,
    811944, 531354, 954230, 3881043, 3900724, -2556880, 2071892, -2797779,
    -3930395, -1528703, -3677745, -3041255, -1452451, 3475950, 2176455, -1585221,
    -1257611, 1939314, -4083598, -1000202, -3190144, -3157330, -3632928, 126922,
    3412210, -983419, 2147896, 2715295, -2967645, -3693493, -411027, -2477047,
    -671102, -1228525, -22981, -1308169, -381987, 1349076, 1852771, -1430430,
    -3343383, 264944, 508951, 3097992, 44288, -1100098, 904516, 3958618,
    -3724342, -8578, 1653064, -3249728, 2389356, -210977, 759969, -1316856,
    189548, -3553272, 3159746, -1851402, -2409325, -177440, 1315589, 1341330,
    1285669, -1584928, -812732, -1439742, -3019102, -3881060, -3628969, 3839961,
    2091667, 3407706, 2316500, 3817976, -3342478, 2244091, -2446433, -3562462,
    266997, 2434439, -1235728, 3513181, -3520352, -3759364, -1197226, -3193378,
    900702, 1859098, 909542, 819034, 495491, -1613174, -43260, -522500,
    -655327, -3122442, 2031748, 3207046, -3556995, -525098, -768622, -3595838,
    342297, 286988, -2437823, 4108315, 3437287, -3342277, 1735879, 203044,
    2842341, 2691481, -2590150, 1265009, 4055324, 1247620, 2486353, 1595974,
    -3767016, 1250494, 2635921, -3548272, -2994039, 1869119, 1903435, -1050970,
    -1333058, 1237275, -3318210, -1430225, -451100, 1312455, 3306115, -1962642,
    -1279661, 1917081, -2546312, -1374803, 1500165, 777191, 2235880, 3406031,
    -542412, -2831860, -1671176, -1846953, -2584293, -3724270, 594136, -3776993,
    -2013608, 2432395, 2454455, -164721, 1957272, 3369112, 185531, -1207385,
    -3183426, 162844, 1616392, 3014001, 810149, 1652634, -3694233, -1799107,
    -3038916, 3523897, 3866901, 269760, 2213111, -975884, 1717735, 472078,
    -426683, 1723600, -1803090, 1910376, -1667432, -1104333, -260646, -3833893,
    -2939036, -2235985, -420899, -2286327, 183443, -976891, 1612842, -3545687,
    -554416, 3919660, -48306, -1362209, 3937738, 1400424, -846154, 1976782
};

MULK_PQ4_UNUSED static inline int32_t mulk_mldsa_mont_reduce(int64_t a) {
    int32_t t = (int32_t)((uint32_t)(int32_t)a * (uint32_t)MULK_MLDSA_QINV);
    int64_t u = a - (int64_t)t * (int64_t)MULK_MLDSA_Q;
    uint64_t ua = (uint64_t)u;
    int64_t hi = (int64_t)(uint32_t)(ua >> 32) - (int64_t)((ua >> 63) << 32);
    return (int32_t)hi;
}

MULK_PQ4_UNUSED static inline int32_t mulk_mldsa_caddq(int32_t a) {
    int32_t r = a % MULK_MLDSA_Q;
    int32_t mask = -(int32_t)(r < 0);
    return r + (mask & MULK_MLDSA_Q);
}

MULK_PQ4_UNUSED static inline int32_t mulk_mldsa_freeze(int32_t a) {
    return mulk_mldsa_caddq(a);
}

MULK_PQ4_UNUSED static inline int32_t mulk_mldsa_reduce32(int32_t a) {
    int64_t t64 = (int64_t)a + (1LL << 22);
    int64_t q = t64 / (1LL << 23);
    int64_t neg_mask = -(int64_t)(t64 < 0 && (t64 & ((1LL << 23) - 1)) != 0);
    q += neg_mask;
    return (int32_t)((int64_t)a - q * (int64_t)MULK_MLDSA_Q);
}

MULK_PQ4_UNUSED static inline void mulk_mldsa_poly_reduce(MulkMldsaPoly* p) {
    for (int i = 0; i < MULK_MLDSA_N; ++i) {
        p->coeffs[i] = mulk_mldsa_reduce32(p->coeffs[i]);
    }
}

MULK_PQ4_UNUSED static inline void mulk_mldsa_poly_caddq(MulkMldsaPoly* p) {
    for (int i = 0; i < MULK_MLDSA_N; ++i) {
        p->coeffs[i] = mulk_mldsa_caddq(p->coeffs[i]);
    }
}

MULK_PQ4_UNUSED static inline void mulk_mldsa_poly_add(
    MulkMldsaPoly* r, const MulkMldsaPoly* a, const MulkMldsaPoly* b
) {
    for (int i = 0; i < MULK_MLDSA_N; ++i) r->coeffs[i] = a->coeffs[i] + b->coeffs[i];
}

MULK_PQ4_UNUSED static inline void mulk_mldsa_poly_sub(
    MulkMldsaPoly* r, const MulkMldsaPoly* a, const MulkMldsaPoly* b
) {
    for (int i = 0; i < MULK_MLDSA_N; ++i) r->coeffs[i] = a->coeffs[i] - b->coeffs[i];
}

MULK_PQ4_UNUSED static inline void mulk_mldsa_ntt(MulkMldsaPoly* a) {
    int k = 0;
    for (int len = 128; len > 0; len >>= 1) {
        for (int start = 0; start < MULK_MLDSA_N; start += 2 * len) {
            int32_t zeta = MULK_MLDSA_ZETAS[++k];
            for (int j = start; j < start + len; ++j) {
                int32_t t = mulk_mldsa_mont_reduce((int64_t)zeta * (int64_t)a->coeffs[j + len]);
                a->coeffs[j + len] = a->coeffs[j] - t;
                a->coeffs[j] = a->coeffs[j] + t;
            }
        }
    }
}

MULK_PQ4_UNUSED static inline void mulk_mldsa_invntt(MulkMldsaPoly* a) {
    static const int32_t F_MONT = 41978; /* R^2 / 256 mod Q */
    int k = 256;
    for (int len = 1; len < MULK_MLDSA_N; len <<= 1) {
        for (int start = 0; start < MULK_MLDSA_N; start += 2 * len) {
            int32_t zeta = -MULK_MLDSA_ZETAS[--k];
            for (int j = start; j < start + len; ++j) {
                int32_t t = a->coeffs[j];
                a->coeffs[j] = t + a->coeffs[j + len];
                a->coeffs[j + len] = t - a->coeffs[j + len];
                a->coeffs[j + len] = mulk_mldsa_mont_reduce((int64_t)zeta * (int64_t)a->coeffs[j + len]);
            }
        }
    }
    for (int j = 0; j < MULK_MLDSA_N; ++j) {
        a->coeffs[j] = mulk_mldsa_mont_reduce((int64_t)F_MONT * (int64_t)a->coeffs[j]);
    }
}

MULK_PQ4_UNUSED static inline void mulk_mldsa_poly_pointwise(
    MulkMldsaPoly* c, const MulkMldsaPoly* a, const MulkMldsaPoly* b
) {
    for (int i = 0; i < MULK_MLDSA_N; ++i) {
        c->coeffs[i] = mulk_mldsa_mont_reduce((int64_t)a->coeffs[i] * (int64_t)b->coeffs[i]);
    }
}

/* Streaming SHAKE-128 / SHAKE-256 helpers (FIPS 204 XOF) */
MULK_PQ4_UNUSED static inline void mulk_mldsa_rej_ntt_poly(
    MulkMldsaPoly* a, const uint8_t rho[32], uint8_t row, uint8_t col
) {
    MulkShakeCtx ctx;
    mulk_keccak_init(&ctx, 168u);
    uint8_t seed_ext[34];
    memcpy(seed_ext, rho, 32u);
    seed_ext[32] = col; /* FIPS 204 RejNTTPoly uses rho || IntegerToBytes(s=col, 1) || IntegerToBytes(r=row, 1) */
    seed_ext[33] = row;
    mulk_keccak_absorb(&ctx, seed_ext, 34u);
    mulk_keccak_finalize(&ctx, 0x1Fu);

    uint8_t buf[168];
    int ctr = 0;
    size_t pos = 168u;
    while (ctr < MULK_MLDSA_N) {
        if (pos + 3u > 168u) {
            uint8_t tail[3];
            size_t rem = 168u - pos;
            for (size_t i = 0; i < rem; ++i) tail[i] = buf[pos + i];
            mulk_keccak_squeeze_block(&ctx, buf);
            if (rem == 1u) {
                uint32_t t = (uint32_t)tail[0] | ((uint32_t)buf[0] << 8) | ((uint32_t)(buf[1] & 0x7Fu) << 16);
                pos = 2u;
                if (t < (uint32_t)MULK_MLDSA_Q) a->coeffs[ctr++] = (int32_t)t;
                continue;
            } else if (rem == 2u) {
                uint32_t t = (uint32_t)tail[0] | ((uint32_t)tail[1] << 8) | ((uint32_t)(buf[0] & 0x7Fu) << 16);
                pos = 1u;
                if (t < (uint32_t)MULK_MLDSA_Q) a->coeffs[ctr++] = (int32_t)t;
                continue;
            }
            pos = 0u;
        }
        uint32_t t = (uint32_t)buf[pos] | ((uint32_t)buf[pos + 1u] << 8) | ((uint32_t)(buf[pos + 2u] & 0x7Fu) << 16);
        pos += 3u;
        if (t < (uint32_t)MULK_MLDSA_Q) a->coeffs[ctr++] = (int32_t)t;
    }
}

MULK_PQ4_UNUSED static inline void mulk_mldsa_rej_bounded_poly(
    MulkMldsaPoly* a, const uint8_t rhoprime[64], uint16_t nonce
) {
    MulkShakeCtx ctx;
    mulk_keccak_init(&ctx, 136u);
    uint8_t seed_ext[66];
    memcpy(seed_ext, rhoprime, 64u);
    seed_ext[64] = (uint8_t)(nonce & 0xFFu);
    seed_ext[65] = (uint8_t)(nonce >> 8);
    mulk_keccak_absorb(&ctx, seed_ext, 66u);
    mulk_keccak_finalize(&ctx, 0x1Fu);

    uint8_t buf[136];
    int ctr = 0;
    while (ctr < MULK_MLDSA_N) {
        mulk_keccak_squeeze_block(&ctx, buf);
        for (size_t i = 0; i < 136u && ctr < MULK_MLDSA_N; ++i) {
            uint8_t b = buf[i];
            int32_t t0 = (int32_t)(b & 0x0Fu);
            int32_t t1 = (int32_t)(b >> 4);
            if (t0 < 9) a->coeffs[ctr++] = 4 - t0;
            if (t1 < 9 && ctr < MULK_MLDSA_N) a->coeffs[ctr++] = 4 - t1;
        }
    }
}

MULK_PQ4_UNUSED static inline void mulk_mldsa_expand_mask_poly(
    MulkMldsaPoly* y, const uint8_t rhoprime[64], uint16_t nonce
) {
    uint8_t seed_ext[66];
    memcpy(seed_ext, rhoprime, 64u);
    seed_ext[64] = (uint8_t)(nonce & 0xFFu);
    seed_ext[65] = (uint8_t)(nonce >> 8);
    uint8_t buf[640]; /* 256 * 20 bits = 640 bytes */
    mulk_shake256(seed_ext, 66u, buf, sizeof(buf));
    for (int i = 0; i < MULK_MLDSA_N / 2; ++i) {
        const uint8_t* p = buf + i * 5;
        uint32_t v0 = ((uint32_t)p[0]) | ((uint32_t)p[1] << 8) | ((uint32_t)(p[2] & 0x0Fu) << 16);
        uint32_t v1 = ((uint32_t)(p[2] >> 4)) | ((uint32_t)p[3] << 4) | ((uint32_t)p[4] << 12);
        y->coeffs[2 * i]     = (int32_t)MULK_MLDSA65_GAMMA1 - (int32_t)v0;
        y->coeffs[2 * i + 1] = (int32_t)MULK_MLDSA65_GAMMA1 - (int32_t)v1;
    }
}

MULK_PQ4_UNUSED static inline void mulk_mldsa_sample_in_ball(
    MulkMldsaPoly* c, const uint8_t c_tilde[MULK_MLDSA65_CTILDE_BYTES]
) {
    MulkShakeCtx ctx;
    mulk_keccak_init(&ctx, 136u);
    mulk_keccak_absorb(&ctx, c_tilde, MULK_MLDSA65_CTILDE_BYTES);
    mulk_keccak_finalize(&ctx, 0x1Fu);

    uint8_t buf[136];
    mulk_keccak_squeeze_block(&ctx, buf);
    uint64_t signs = mulk_pq_load_le64(buf);
    size_t pos = 8u;
    memset(c->coeffs, 0, sizeof(c->coeffs));
    for (int i = MULK_MLDSA_N - MULK_MLDSA65_TAU; i < MULK_MLDSA_N; ++i) {
        uint8_t j;
        for (;;) {
            if (pos >= 136u) {
                mulk_keccak_squeeze_block(&ctx, buf);
                pos = 0u;
            }
            j = buf[pos++];
            if ((int)j <= i) break;
        }
        c->coeffs[i] = c->coeffs[j];
        c->coeffs[j] = (int32_t)(1 - 2 * (int)(signs & 1ULL));
        signs >>= 1;
    }
}

/* Power2Round, Decompose, Hints */
MULK_PQ4_UNUSED static inline int32_t mulk_mldsa_power2round(int32_t a, int32_t* a0) {
    int32_t r = mulk_mldsa_caddq(a);
    int32_t a1 = (r + (1 << (MULK_MLDSA_D - 1)) - 1) >> MULK_MLDSA_D;
    *a0 = r - (a1 << MULK_MLDSA_D);
    return a1;
}

MULK_PQ4_UNUSED static inline int32_t mulk_mldsa_decompose(int32_t a, int32_t* a0) {
    int32_t r = mulk_mldsa_caddq(a);
    int32_t a1 = (r + 127) >> 7;
    a1 = (a1 * 1025 + (1 << 21)) >> 22;
    a1 &= 15;
    int32_t rem = r - a1 * (2 * MULK_MLDSA65_GAMMA2);
    int32_t half_q_mask = -(int32_t)(rem > (MULK_MLDSA_Q - 1) / 2);
    rem -= (half_q_mask & MULK_MLDSA_Q);
    *a0 = rem;
    return a1;
}

MULK_PQ4_UNUSED static inline int32_t mulk_mldsa_highbits(int32_t a) {
    int32_t dummy;
    return mulk_mldsa_decompose(a, &dummy);
}

MULK_PQ4_UNUSED static inline uint8_t mulk_mldsa_make_hint(int32_t z, int32_t r) {
    return (uint8_t)(mulk_mldsa_highbits(r) != mulk_mldsa_highbits(r + z));
}

MULK_PQ4_UNUSED static inline int32_t mulk_mldsa_use_hint(uint8_t h, int32_t r) {
    int32_t r0;
    int32_t r1 = mulk_mldsa_decompose(r, &r0);
    int32_t hmask = -(int32_t)(h != 0u);
    int32_t pos = -(int32_t)(r0 > 0);
    int32_t delta = (pos & 1) | (~pos & -1);
    int32_t shifted = (r1 + delta) & 15;
    return (hmask & shifted) | (~hmask & r1);
}

MULK_PQ4_UNUSED static inline int32_t mulk_mldsa_poly_chknorm(const MulkMldsaPoly* p, int32_t bound) {
    uint32_t bad = 0u;
    for (int i = 0; i < MULK_MLDSA_N; ++i) {
        int32_t v = p->coeffs[i];
        uint32_t neg = (uint32_t)(-(int32_t)(v < 0));
        int32_t av = (int32_t)(((uint32_t)v ^ neg) - neg);
        bad |= (uint32_t)(av >= bound);
    }
    return (int32_t)bad;
}

/* Packing / Unpacking helpers */
MULK_PQ4_UNUSED static inline void mulk_mldsa_polyt1_pack(uint8_t out[320], const MulkMldsaPoly* a) {
    for (int i = 0; i < MULK_MLDSA_N / 4; ++i) {
        uint32_t c0 = (uint32_t)a->coeffs[4 * i + 0];
        uint32_t c1 = (uint32_t)a->coeffs[4 * i + 1];
        uint32_t c2 = (uint32_t)a->coeffs[4 * i + 2];
        uint32_t c3 = (uint32_t)a->coeffs[4 * i + 3];
        out[5 * i + 0] = (uint8_t)c0;
        out[5 * i + 1] = (uint8_t)((c0 >> 8) | (c1 << 2));
        out[5 * i + 2] = (uint8_t)((c1 >> 6) | (c2 << 4));
        out[5 * i + 3] = (uint8_t)((c2 >> 4) | (c3 << 6));
        out[5 * i + 4] = (uint8_t)(c3 >> 2);
    }
}

MULK_PQ4_UNUSED static inline void mulk_mldsa_polyt1_unpack(MulkMldsaPoly* a, const uint8_t in[320]) {
    for (int i = 0; i < MULK_MLDSA_N / 4; ++i) {
        a->coeffs[4 * i + 0] = (int32_t)(((uint32_t)in[5 * i + 0] | ((uint32_t)in[5 * i + 1] << 8)) & 0x3FFu);
        a->coeffs[4 * i + 1] = (int32_t)((((uint32_t)in[5 * i + 1] >> 2) | ((uint32_t)in[5 * i + 2] << 6)) & 0x3FFu);
        a->coeffs[4 * i + 2] = (int32_t)((((uint32_t)in[5 * i + 2] >> 4) | ((uint32_t)in[5 * i + 3] << 4)) & 0x3FFu);
        a->coeffs[4 * i + 3] = (int32_t)((((uint32_t)in[5 * i + 3] >> 6) | ((uint32_t)in[5 * i + 4] << 2)) & 0x3FFu);
    }
}

MULK_PQ4_UNUSED static inline void mulk_mldsa_polyt0_pack(uint8_t out[416], const MulkMldsaPoly* a) {
    const uint32_t half = 1u << (MULK_MLDSA_D - 1);
    for (int i = 0; i < MULK_MLDSA_N / 8; ++i) {
        uint32_t t[8];
        for (int j = 0; j < 8; ++j) t[j] = (uint32_t)((int32_t)half - a->coeffs[8 * i + j]);
        out[13 * i + 0]  = (uint8_t)t[0];
        out[13 * i + 1]  = (uint8_t)((t[0] >> 8) | (t[1] << 5));
        out[13 * i + 2]  = (uint8_t)(t[1] >> 3);
        out[13 * i + 3]  = (uint8_t)((t[1] >> 11) | (t[2] << 2));
        out[13 * i + 4]  = (uint8_t)((t[2] >> 6) | (t[3] << 7));
        out[13 * i + 5]  = (uint8_t)(t[3] >> 1);
        out[13 * i + 6]  = (uint8_t)((t[3] >> 9) | (t[4] << 4));
        out[13 * i + 7]  = (uint8_t)(t[4] >> 4);
        out[13 * i + 8]  = (uint8_t)((t[4] >> 12) | (t[5] << 1));
        out[13 * i + 9]  = (uint8_t)((t[5] >> 7) | (t[6] << 6));
        out[13 * i + 10] = (uint8_t)(t[6] >> 2);
        out[13 * i + 11] = (uint8_t)((t[6] >> 10) | (t[7] << 3));
        out[13 * i + 12] = (uint8_t)(t[7] >> 5);
    }
}

MULK_PQ4_UNUSED static inline void mulk_mldsa_polyt0_unpack(MulkMldsaPoly* a, const uint8_t in[416]) {
    const int32_t half = 1 << (MULK_MLDSA_D - 1);
    for (int i = 0; i < MULK_MLDSA_N / 8; ++i) {
        const uint8_t* p = in + 13 * i;
        uint32_t t[8];
        t[0] = ((uint32_t)p[0] | ((uint32_t)p[1] << 8)) & 0x1FFFu;
        t[1] = (((uint32_t)p[1] >> 5) | ((uint32_t)p[2] << 3) | ((uint32_t)p[3] << 11)) & 0x1FFFu;
        t[2] = (((uint32_t)p[3] >> 2) | ((uint32_t)p[4] << 6)) & 0x1FFFu;
        t[3] = (((uint32_t)p[4] >> 7) | ((uint32_t)p[5] << 1) | ((uint32_t)p[6] << 9)) & 0x1FFFu;
        t[4] = (((uint32_t)p[6] >> 4) | ((uint32_t)p[7] << 4) | ((uint32_t)p[8] << 12)) & 0x1FFFu;
        t[5] = (((uint32_t)p[8] >> 1) | ((uint32_t)p[9] << 7)) & 0x1FFFu;
        t[6] = (((uint32_t)p[9] >> 6) | ((uint32_t)p[10] << 2) | ((uint32_t)p[11] << 10)) & 0x1FFFu;
        t[7] = (((uint32_t)p[11] >> 3) | ((uint32_t)p[12] << 5)) & 0x1FFFu;
        for (int j = 0; j < 8; ++j) a->coeffs[8 * i + j] = half - (int32_t)t[j];
    }
}

MULK_PQ4_UNUSED static inline void mulk_mldsa_polyeta_pack(uint8_t out[128], const MulkMldsaPoly* a) {
    for (int i = 0; i < MULK_MLDSA_N / 2; ++i) {
        uint8_t t0 = (uint8_t)(MULK_MLDSA65_ETA - a->coeffs[2 * i + 0]);
        uint8_t t1 = (uint8_t)(MULK_MLDSA65_ETA - a->coeffs[2 * i + 1]);
        out[i] = (uint8_t)(t0 | (t1 << 4));
    }
}

MULK_PQ4_UNUSED static inline void mulk_mldsa_polyeta_unpack(MulkMldsaPoly* a, const uint8_t in[128]) {
    for (int i = 0; i < MULK_MLDSA_N / 2; ++i) {
        a->coeffs[2 * i + 0] = MULK_MLDSA65_ETA - (int32_t)(in[i] & 0x0Fu);
        a->coeffs[2 * i + 1] = MULK_MLDSA65_ETA - (int32_t)(in[i] >> 4);
    }
}

MULK_PQ4_UNUSED static inline void mulk_mldsa_polyz_pack(uint8_t out[640], const MulkMldsaPoly* a) {
    for (int i = 0; i < MULK_MLDSA_N / 2; ++i) {
        uint32_t t0 = (uint32_t)(MULK_MLDSA65_GAMMA1 - a->coeffs[2 * i + 0]);
        uint32_t t1 = (uint32_t)(MULK_MLDSA65_GAMMA1 - a->coeffs[2 * i + 1]);
        out[5 * i + 0] = (uint8_t)t0;
        out[5 * i + 1] = (uint8_t)(t0 >> 8);
        out[5 * i + 2] = (uint8_t)((t0 >> 16) | (t1 << 4));
        out[5 * i + 3] = (uint8_t)(t1 >> 4);
        out[5 * i + 4] = (uint8_t)(t1 >> 12);
    }
}

MULK_PQ4_UNUSED static inline void mulk_mldsa_polyz_unpack(MulkMldsaPoly* a, const uint8_t in[640]) {
    for (int i = 0; i < MULK_MLDSA_N / 2; ++i) {
        const uint8_t* p = in + 5 * i;
        uint32_t t0 = (uint32_t)p[0] | ((uint32_t)p[1] << 8) | ((uint32_t)(p[2] & 0x0Fu) << 16);
        uint32_t t1 = ((uint32_t)(p[2] >> 4)) | ((uint32_t)p[3] << 4) | ((uint32_t)p[4] << 12);
        a->coeffs[2 * i + 0] = MULK_MLDSA65_GAMMA1 - (int32_t)t0;
        a->coeffs[2 * i + 1] = MULK_MLDSA65_GAMMA1 - (int32_t)t1;
    }
}

MULK_PQ4_UNUSED static inline void mulk_mldsa_polyw1_pack(uint8_t out[128], const MulkMldsaPoly* a) {
    for (int i = 0; i < MULK_MLDSA_N / 2; ++i) {
        out[i] = (uint8_t)((uint8_t)a->coeffs[2 * i + 0] | ((uint8_t)a->coeffs[2 * i + 1] << 4));
    }
}

/* Streaming Matrix-Vector product row helper (computes row r of A * v_hat in NTT domain) */
MULK_PQ4_UNUSED static inline void mulk_mldsa_mat_row_acc(
    MulkMldsaPoly* acc, const uint8_t rho[32], uint8_t row,
    const MulkMldsaPoly v_hat[MULK_MLDSA65_L]
) {
    MulkMldsaPoly a_ij, prod;
    memset(acc->coeffs, 0, sizeof(acc->coeffs));
    for (uint8_t j = 0; j < MULK_MLDSA65_L; ++j) {
        mulk_mldsa_rej_ntt_poly(&a_ij, rho, row, j);
        mulk_mldsa_poly_pointwise(&prod, &a_ij, &v_hat[j]);
        mulk_mldsa_poly_add(acc, acc, &prod);
    }
}

/* FIPS 204 ML-DSA-65 KeyGen */
MULK_PQ4_UNUSED static inline int mulk_mldsa65_keygen(
    const uint8_t xi[32],
    uint8_t pk[MULK_MLDSA65_PK_BYTES],
    uint8_t sk[MULK_MLDSA65_SK_BYTES]
) {
    uint8_t xi_dom[34], seedbuf[128];
    memcpy(xi_dom, xi, 32u);
    xi_dom[32] = (uint8_t)MULK_MLDSA65_K;
    xi_dom[33] = (uint8_t)MULK_MLDSA65_L;
    mulk_shake256(xi_dom, 34u, seedbuf, 128u);
    const uint8_t* rho = seedbuf;
    const uint8_t* rhoprime = seedbuf + 32;
    const uint8_t* kseed = seedbuf + 96;

    MulkMldsaPoly s1[MULK_MLDSA65_L], s1_hat[MULK_MLDSA65_L];
    MulkMldsaPoly s2[MULK_MLDSA65_K];
    for (uint16_t i = 0; i < MULK_MLDSA65_L; ++i) {
        mulk_mldsa_rej_bounded_poly(&s1[i], rhoprime, i);
        s1_hat[i] = s1[i];
        mulk_mldsa_ntt(&s1_hat[i]);
    }
    for (uint16_t i = 0; i < MULK_MLDSA65_K; ++i) {
        mulk_mldsa_rej_bounded_poly(&s2[i], rhoprime, (uint16_t)(MULK_MLDSA65_L + i));
    }

    memcpy(pk, rho, 32u);
    uint8_t* t0_ptr = sk + 32u + 32u + 64u + (size_t)MULK_MLDSA65_L * 128u + (size_t)MULK_MLDSA65_K * 128u;
    for (uint8_t i = 0; i < MULK_MLDSA65_K; ++i) {
        MulkMldsaPoly t, t1, t0;
        mulk_mldsa_mat_row_acc(&t, rho, i, s1_hat);
        mulk_mldsa_invntt(&t);
        mulk_mldsa_poly_add(&t, &t, &s2[i]);
        mulk_mldsa_poly_caddq(&t);
        for (int c = 0; c < MULK_MLDSA_N; ++c) {
            t1.coeffs[c] = mulk_mldsa_power2round(t.coeffs[c], &t0.coeffs[c]);
        }
        mulk_mldsa_polyt1_pack(pk + 32u + (size_t)i * 320u, &t1);
        mulk_mldsa_polyt0_pack(t0_ptr + (size_t)i * 416u, &t0);
    }

    uint8_t tr[64];
    mulk_shake256(pk, MULK_MLDSA65_PK_BYTES, tr, 64u);
    memcpy(sk, rho, 32u);
    memcpy(sk + 32u, kseed, 32u);
    memcpy(sk + 64u, tr, 64u);
    uint8_t* p_s1 = sk + 128u;
    uint8_t* p_s2 = p_s1 + (size_t)MULK_MLDSA65_L * 128u;
    for (int i = 0; i < MULK_MLDSA65_L; ++i) mulk_mldsa_polyeta_pack(p_s1 + (size_t)i * 128u, &s1[i]);
    for (int i = 0; i < MULK_MLDSA65_K; ++i) mulk_mldsa_polyeta_pack(p_s2 + (size_t)i * 128u, &s2[i]);
    return 0;
}

/* FIPS 204 ML-DSA-65 Sign (pure ML-DSA empty context) */
MULK_PQ4_UNUSED static inline int mulk_mldsa65_sign(
    const uint8_t sk[MULK_MLDSA65_SK_BYTES],
    const uint8_t* msg,
    size_t mlen,
    const uint8_t rnd[32],
    uint8_t sig[MULK_MLDSA65_SIG_BYTES]
) {
    const uint8_t* rho = sk;
    const uint8_t* kseed = sk + 32u;
    const uint8_t* tr = sk + 64u;
    const uint8_t* p_s1 = sk + 128u;
    const uint8_t* p_s2 = p_s1 + (size_t)MULK_MLDSA65_L * 128u;
    const uint8_t* p_t0 = p_s2 + (size_t)MULK_MLDSA65_K * 128u;

    MulkShakeCtx mctx;
    mulk_keccak_init(&mctx, 136u);
    uint8_t domain_hdr[2] = {0x00u, 0x00u};
    mulk_keccak_absorb(&mctx, tr, 64u);
    mulk_keccak_absorb(&mctx, domain_hdr, 2u);
    if (msg && mlen > 0u) mulk_keccak_absorb(&mctx, msg, mlen);
    mulk_keccak_finalize(&mctx, 0x1Fu);
    uint8_t blk[136], mu[64];
    mulk_keccak_squeeze_block(&mctx, blk);
    memcpy(mu, blk, 64u);

    uint8_t rhoprime_in[128], rhoprime[64];
    memcpy(rhoprime_in, kseed, 32u);
    memcpy(rhoprime_in + 32u, rnd, 32u);
    memcpy(rhoprime_in + 64u, mu, 64u);
    mulk_shake256(rhoprime_in, 128u, rhoprime, 64u);

    MulkMldsaPoly s1_hat[MULK_MLDSA65_L], s2_hat[MULK_MLDSA65_K], t0_hat[MULK_MLDSA65_K];
    for (int i = 0; i < MULK_MLDSA65_L; ++i) {
        mulk_mldsa_polyeta_unpack(&s1_hat[i], p_s1 + (size_t)i * 128u);
        mulk_mldsa_ntt(&s1_hat[i]);
    }
    for (int i = 0; i < MULK_MLDSA65_K; ++i) {
        mulk_mldsa_polyeta_unpack(&s2_hat[i], p_s2 + (size_t)i * 128u);
        mulk_mldsa_ntt(&s2_hat[i]);
        mulk_mldsa_polyt0_unpack(&t0_hat[i], p_t0 + (size_t)i * 416u);
        mulk_mldsa_ntt(&t0_hat[i]);
    }

    uint16_t kappa = 0u;
    for (int attempt = 0; attempt < 256; ++attempt) {
        MulkMldsaPoly y[MULK_MLDSA65_L], y_hat[MULK_MLDSA65_L];
        MulkMldsaPoly w[MULK_MLDSA65_K], w1[MULK_MLDSA65_K];
        uint8_t w1_packed[MULK_MLDSA65_K * 128];

        for (uint16_t i = 0; i < MULK_MLDSA65_L; ++i) {
            mulk_mldsa_expand_mask_poly(&y[i], rhoprime, (uint16_t)(kappa + i));
            y_hat[i] = y[i];
            mulk_mldsa_ntt(&y_hat[i]);
        }
        kappa = (uint16_t)(kappa + MULK_MLDSA65_L);

        for (uint8_t i = 0; i < MULK_MLDSA65_K; ++i) {
            mulk_mldsa_mat_row_acc(&w[i], rho, i, y_hat);
            mulk_mldsa_invntt(&w[i]);
            mulk_mldsa_poly_caddq(&w[i]);
            for (int c = 0; c < MULK_MLDSA_N; ++c) {
                w1[i].coeffs[c] = mulk_mldsa_highbits(w[i].coeffs[c]);
            }
            mulk_mldsa_polyw1_pack(w1_packed + (size_t)i * 128u, &w1[i]);
        }

        MulkShakeCtx cctx;
        mulk_keccak_init(&cctx, 136u);
        mulk_keccak_absorb(&cctx, mu, 64u);
        mulk_keccak_absorb(&cctx, w1_packed, sizeof(w1_packed));
        mulk_keccak_finalize(&cctx, 0x1Fu);
        mulk_keccak_squeeze_block(&cctx, blk);
        uint8_t c_tilde[MULK_MLDSA65_CTILDE_BYTES];
        memcpy(c_tilde, blk, MULK_MLDSA65_CTILDE_BYTES);

        MulkMldsaPoly cp;
        mulk_mldsa_sample_in_ball(&cp, c_tilde);
        mulk_mldsa_ntt(&cp);

        MulkMldsaPoly z[MULK_MLDSA65_L];
        int reject = 0;
        for (int i = 0; i < MULK_MLDSA65_L; ++i) {
            mulk_mldsa_poly_pointwise(&z[i], &cp, &s1_hat[i]);
            mulk_mldsa_invntt(&z[i]);
            mulk_mldsa_poly_add(&z[i], &z[i], &y[i]);
            mulk_mldsa_poly_reduce(&z[i]);
            if (mulk_mldsa_poly_chknorm(&z[i], MULK_MLDSA65_GAMMA1 - MULK_MLDSA65_BETA)) {
                reject = 1;
                break;
            }
        }
        if (reject) continue;

        MulkMldsaPoly w0_minus_cs2[MULK_MLDSA65_K];
        for (int i = 0; i < MULK_MLDSA65_K; ++i) {
            MulkMldsaPoly cs2, r0_poly;
            mulk_mldsa_poly_pointwise(&cs2, &cp, &s2_hat[i]);
            mulk_mldsa_invntt(&cs2);
            mulk_mldsa_poly_sub(&w0_minus_cs2[i], &w[i], &cs2);
            mulk_mldsa_poly_reduce(&w0_minus_cs2[i]);
            for (int c = 0; c < MULK_MLDSA_N; ++c) {
                (void)mulk_mldsa_decompose(w0_minus_cs2[i].coeffs[c], &r0_poly.coeffs[c]);
            }
            if (mulk_mldsa_poly_chknorm(&r0_poly, MULK_MLDSA65_GAMMA2 - MULK_MLDSA65_BETA)) {
                reject = 1;
                break;
            }
        }
        if (reject) continue;

        uint8_t h_packed[MULK_MLDSA65_OMEGA + MULK_MLDSA65_K];
        memset(h_packed, 0, sizeof(h_packed));
        int h_total = 0;
        for (int i = 0; i < MULK_MLDSA65_K; ++i) {
            MulkMldsaPoly ct0, h_r;
            mulk_mldsa_poly_pointwise(&ct0, &cp, &t0_hat[i]);
            mulk_mldsa_invntt(&ct0);
            mulk_mldsa_poly_reduce(&ct0);
            if (mulk_mldsa_poly_chknorm(&ct0, MULK_MLDSA65_GAMMA2)) {
                reject = 1;
                break;
            }
            mulk_mldsa_poly_add(&h_r, &w0_minus_cs2[i], &ct0);
            mulk_mldsa_poly_caddq(&h_r);
            for (int c = 0; c < MULK_MLDSA_N; ++c) {
                if (mulk_mldsa_make_hint(-ct0.coeffs[c], h_r.coeffs[c])) {
                    if (h_total >= MULK_MLDSA65_OMEGA) { reject = 1; break; }
                    h_packed[h_total++] = (uint8_t)c;
                }
            }
            if (reject) break;
            h_packed[MULK_MLDSA65_OMEGA + i] = (uint8_t)h_total;
        }
        if (reject) continue;

        memcpy(sig, c_tilde, MULK_MLDSA65_CTILDE_BYTES);
        uint8_t* p_z = sig + MULK_MLDSA65_CTILDE_BYTES;
        for (int i = 0; i < MULK_MLDSA65_L; ++i) {
            mulk_mldsa_polyz_pack(p_z + (size_t)i * 640u, &z[i]);
        }
        memcpy(p_z + (size_t)MULK_MLDSA65_L * 640u, h_packed, sizeof(h_packed));
        mulk_pq_zeroize(s1_hat, sizeof(s1_hat));
        mulk_pq_zeroize(s2_hat, sizeof(s2_hat));
        mulk_pq_zeroize(t0_hat, sizeof(t0_hat));
        mulk_pq_zeroize(y, sizeof(y));
        mulk_pq_zeroize(y_hat, sizeof(y_hat));
        mulk_pq_zeroize(z, sizeof(z));
        mulk_pq_zeroize(rhoprime_in, sizeof(rhoprime_in));
        mulk_pq_zeroize(rhoprime, sizeof(rhoprime));
        return 0;
    }
    mulk_pq_zeroize(s1_hat, sizeof(s1_hat));
    mulk_pq_zeroize(s2_hat, sizeof(s2_hat));
    mulk_pq_zeroize(t0_hat, sizeof(t0_hat));
    mulk_pq_zeroize(rhoprime_in, sizeof(rhoprime_in));
    mulk_pq_zeroize(rhoprime, sizeof(rhoprime));
    return -1;
}

/* FIPS 204 ML-DSA-65 Verify (pure ML-DSA empty context, constant-time c_tilde check) */
MULK_PQ4_UNUSED static inline bool mulk_mldsa65_verify(
    const uint8_t pk[MULK_MLDSA65_PK_BYTES],
    const uint8_t* msg,
    size_t mlen,
    const uint8_t sig[MULK_MLDSA65_SIG_BYTES]
) {
    const uint8_t* rho = pk;
    const uint8_t* p_t1 = pk + 32u;
    const uint8_t* c_tilde = sig;
    const uint8_t* p_z = sig + MULK_MLDSA65_CTILDE_BYTES;
    const uint8_t* p_h = p_z + (size_t)MULK_MLDSA65_L * 640u;

    MulkMldsaPoly z[MULK_MLDSA65_L], z_hat[MULK_MLDSA65_L];
    for (int i = 0; i < MULK_MLDSA65_L; ++i) {
        mulk_mldsa_polyz_unpack(&z[i], p_z + (size_t)i * 640u);
        if (mulk_mldsa_poly_chknorm(&z[i], MULK_MLDSA65_GAMMA1 - MULK_MLDSA65_BETA)) return false;
        z_hat[i] = z[i];
        mulk_mldsa_ntt(&z_hat[i]);
    }

    /* Validate hint encoding strictly per FIPS 204 Algorithm 21 HintBitUnpack */
    uint8_t hints[MULK_MLDSA65_K][MULK_MLDSA_N];
    memset(hints, 0, sizeof(hints));
    int h_k = 0;
    for (int i = 0; i < MULK_MLDSA65_K; ++i) {
        int end = (int)p_h[MULK_MLDSA65_OMEGA + i];
        if (end < h_k || end > MULK_MLDSA65_OMEGA) return false;
        for (int j = h_k; j < end; ++j) {
            if (j > h_k && p_h[j] <= p_h[j - 1]) return false;
            hints[i][p_h[j]] = 1u;
        }
        h_k = end;
    }
    for (int j = h_k; j < MULK_MLDSA65_OMEGA; ++j) {
        if (p_h[j] != 0u) return false;
    }

    uint8_t tr[64], blk[136], mu[64];
    mulk_shake256(pk, MULK_MLDSA65_PK_BYTES, tr, 64u);
    MulkShakeCtx mctx;
    mulk_keccak_init(&mctx, 136u);
    uint8_t domain_hdr[2] = {0x00u, 0x00u};
    mulk_keccak_absorb(&mctx, tr, 64u);
    mulk_keccak_absorb(&mctx, domain_hdr, 2u);
    if (msg && mlen > 0u) mulk_keccak_absorb(&mctx, msg, mlen);
    mulk_keccak_finalize(&mctx, 0x1Fu);
    mulk_keccak_squeeze_block(&mctx, blk);
    memcpy(mu, blk, 64u);

    MulkMldsaPoly cp;
    mulk_mldsa_sample_in_ball(&cp, c_tilde);
    mulk_mldsa_ntt(&cp);

    uint8_t w1_packed[MULK_MLDSA65_K * 128];
    for (uint8_t i = 0; i < MULK_MLDSA65_K; ++i) {
        MulkMldsaPoly az, t1, ct1, w_approx, w1;
        mulk_mldsa_mat_row_acc(&az, rho, i, z_hat);
        mulk_mldsa_polyt1_unpack(&t1, p_t1 + (size_t)i * 320u);
        for (int c = 0; c < MULK_MLDSA_N; ++c) {
            t1.coeffs[c] = (int32_t)((uint32_t)t1.coeffs[c] << MULK_MLDSA_D);
        }
        mulk_mldsa_ntt(&t1);
        mulk_mldsa_poly_pointwise(&ct1, &cp, &t1);
        mulk_mldsa_poly_sub(&w_approx, &az, &ct1);
        mulk_mldsa_poly_reduce(&w_approx);
        mulk_mldsa_invntt(&w_approx);
        mulk_mldsa_poly_caddq(&w_approx);
        for (int c = 0; c < MULK_MLDSA_N; ++c) {
            w1.coeffs[c] = mulk_mldsa_use_hint(hints[i][c], w_approx.coeffs[c]);
        }
        mulk_mldsa_polyw1_pack(w1_packed + (size_t)i * 128u, &w1);
    }

    MulkShakeCtx cctx;
    mulk_keccak_init(&cctx, 136u);
    mulk_keccak_absorb(&cctx, mu, 64u);
    mulk_keccak_absorb(&cctx, w1_packed, sizeof(w1_packed));
    mulk_keccak_finalize(&cctx, 0x1Fu);
    mulk_keccak_squeeze_block(&cctx, blk);

    uint8_t diff = 0u;
    for (size_t i = 0; i < MULK_MLDSA65_CTILDE_BYTES; ++i) {
        diff |= (uint8_t)(c_tilde[i] ^ blk[i]);
    }
    return diff == 0u;
}

MULK_PQ4_UNUSED static inline bool mulk_mldsa65_selftest(void) {
    uint8_t xi[32], rnd[32];
    for (int i = 0; i < 32; ++i) {
        xi[i] = (uint8_t)(0x21 + i * 3);
        rnd[i] = 0u;
    }
    uint8_t pk[MULK_MLDSA65_PK_BYTES], sk[MULK_MLDSA65_SK_BYTES], sig[MULK_MLDSA65_SIG_BYTES];
    if (mulk_mldsa65_keygen(xi, pk, sk) != 0) return false;
    const char* msg = "mulk-fips204-mldsa65-kat";
    if (mulk_mldsa65_sign(sk, (const uint8_t*)msg, strlen(msg), rnd, sig) != 0) return false;
    if (!mulk_mldsa65_verify(pk, (const uint8_t*)msg, strlen(msg), sig)) return false;

    /* Mutated message or signature must be rejected */
    if (mulk_mldsa65_verify(pk, (const uint8_t*)"mulk-fips204-mldsa65-bad", 24u, sig)) return false;
    sig[60] ^= 0x01u;
    if (mulk_mldsa65_verify(pk, (const uint8_t*)msg, strlen(msg), sig)) return false;
    sig[60] ^= 0x01u;
    pk[40] ^= 0x01u;
    if (mulk_mldsa65_verify(pk, (const uint8_t*)msg, strlen(msg), sig)) return false;
    return true;
}

MULK_PQ4_UNUSED static inline bool mulk_mldsa65_sign_verify_str(uint64_t key_seed, const char* msg) {
    uint8_t xi[32], rnd[32];
    for (int i = 0; i < 32; ++i) {
        xi[i] = (uint8_t)((key_seed >> ((i & 7) * 8)) ^ (uint64_t)(i * 17u));
        rnd[i] = 0u;
    }
    uint8_t pk[MULK_MLDSA65_PK_BYTES], sk[MULK_MLDSA65_SK_BYTES], sig[MULK_MLDSA65_SIG_BYTES];
    if (mulk_mldsa65_keygen(xi, pk, sk) != 0) return false;
    const char* m = msg ? msg : "";
    size_t mlen = strlen(m);
    if (mulk_mldsa65_sign(sk, (const uint8_t*)m, mlen, rnd, sig) != 0) return false;
    return mulk_mldsa65_verify(pk, (const uint8_t*)m, mlen, sig);
}

MULK_PQ4_UNUSED static inline uint64_t mulk_mldsa65_sign_digest_u64(uint64_t key_seed, const char* msg) {
    uint8_t xi[32], rnd[32];
    for (int i = 0; i < 32; ++i) {
        xi[i] = (uint8_t)((key_seed >> ((i & 7) * 8)) ^ (uint64_t)(i * 17u));
        rnd[i] = 0u;
    }
    uint8_t pk[MULK_MLDSA65_PK_BYTES], sk[MULK_MLDSA65_SK_BYTES], sig[MULK_MLDSA65_SIG_BYTES];
    if (mulk_mldsa65_keygen(xi, pk, sk) != 0) return 0ULL;
    const char* m = msg ? msg : "";
    size_t mlen = strlen(m);
    if (mulk_mldsa65_sign(sk, (const uint8_t*)m, mlen, rnd, sig) != 0) return 0ULL;
    if (!mulk_mldsa65_verify(pk, (const uint8_t*)m, mlen, sig)) return 0ULL;
    uint64_t acc = 0ULL;
    for (int i = 0; i < 8; ++i) acc |= ((uint64_t)sig[i]) << (i * 8);
    return acc;
}

typedef struct {
    uint8_t pk[MULK_MLDSA65_PK_BYTES];
    uint8_t sk[MULK_MLDSA65_SK_BYTES];
    uint8_t sig[MULK_MLDSA65_SIG_BYTES];
} MulkMldsa65Tls;

MULK_PQ4_UNUSED static _Thread_local MulkMldsa65Tls mulk_mldsa65_tls = {{0}, {0}, {0}};

MULK_PQ4_UNUSED static inline int64_t mulk_mldsa65_tls_keygen(void) {
    uint8_t xi[32];
    if (mulk_fips_os_entropy(xi, sizeof(xi)) != 0) {
        mulk_pq_zeroize(xi, sizeof(xi));
        return -1;
    }
    int rc = mulk_mldsa65_keygen(xi, mulk_mldsa65_tls.pk, mulk_mldsa65_tls.sk);
    mulk_pq_zeroize(xi, sizeof(xi));
    return rc == 0 ? 0 : -1;
}

MULK_PQ4_UNUSED static inline int64_t mulk_mldsa65_tls_read_pk(int64_t idx) {
    if (idx < 0 || idx >= MULK_MLDSA65_PK_BYTES) return 0;
    return (int64_t)mulk_mldsa65_tls.pk[idx];
}

MULK_PQ4_UNUSED static inline int64_t mulk_mldsa65_tls_read_sk(int64_t idx) {
    if (idx < 0 || idx >= MULK_MLDSA65_SK_BYTES) return 0;
    return (int64_t)mulk_mldsa65_tls.sk[idx];
}

MULK_PQ4_UNUSED static inline int64_t mulk_mldsa65_tls_sign_bytes(MulkBytes sk, MulkBytes msg) {
    if (!sk.data || sk.len != MULK_MLDSA65_SK_BYTES || msg.len < 0) return -1;
    if (msg.len > 0 && !msg.data) return -1;
    uint8_t rnd[32];
    if (mulk_fips_os_entropy(rnd, sizeof(rnd)) != 0) {
        mulk_pq_zeroize(rnd, sizeof(rnd));
        return -1;
    }
    static const uint8_t empty_msg[1] = {0};
    const uint8_t* mp = msg.len > 0 ? msg.data : empty_msg;
    int rc = mulk_mldsa65_sign(sk.data, mp, (size_t)msg.len, rnd, mulk_mldsa65_tls.sig);
    mulk_pq_zeroize(rnd, sizeof(rnd));
    return rc == 0 ? 0 : -1;
}

MULK_PQ4_UNUSED static inline int64_t mulk_mldsa65_tls_read_sig(int64_t idx) {
    if (idx < 0 || idx >= MULK_MLDSA65_SIG_BYTES) return 0;
    return (int64_t)mulk_mldsa65_tls.sig[idx];
}

MULK_PQ4_UNUSED static inline void mulk_mldsa65_tls_wipe(void) {
    mulk_pq_zeroize(&mulk_mldsa65_tls, sizeof(mulk_mldsa65_tls));
}

MULK_PQ4_UNUSED static inline bool mulk_mldsa65_verify_bytes(MulkBytes pk, MulkBytes msg, MulkBytes sig) {
    if (!pk.data || pk.len != MULK_MLDSA65_PK_BYTES || !sig.data || sig.len != MULK_MLDSA65_SIG_BYTES || msg.len < 0) {
        return false;
    }
    if (msg.len > 0 && !msg.data) return false;
    static const uint8_t empty_msg[1] = {0};
    const uint8_t* mp = msg.len > 0 ? msg.data : empty_msg;
    return mulk_mldsa65_verify(pk.data, mp, (size_t)msg.len, sig.data);
}

#endif // MULK_FIPS204_RT_H
