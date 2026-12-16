// std/crypto/ed25519_rt.h — Standalone ISO C17 RFC 8032 Ed25519 + SHA-512 + binary SHA-256 runtime for Mulk.
#ifndef MULK_ED25519_RT_H
#define MULK_ED25519_RT_H

#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "std/crypto/sha256_rt.h"

#ifdef __GNUC__
#define MULK_ED_UNUSED __attribute__((unused))
#else
#define MULK_ED_UNUSED
#endif

static inline uint64_t mulk_rotr64(uint64_t x, unsigned n) {
    return (x >> n) | (x << (64u - n));
}

static inline void mulk_sha512(const uint8_t* data, size_t len, uint8_t out[64]) {
    static const uint64_t K[80] = {
        0x428a2f98d728ae22ULL, 0x7137449123ef65cdULL, 0xb5c0fbcfec4d3b2fULL, 0xe9b5dba58189dbbcULL,
        0x3956c25bf348b538ULL, 0x59f111f1b605d019ULL, 0x923f82a4af194f9bULL, 0xab1c5ed5da6d8118ULL,
        0xd807aa98a3030242ULL, 0x12835b0145706fbeULL, 0x243185be4ee4b28cULL, 0x550c7dc3d5ffb4e2ULL,
        0x72be5d74f27b896fULL, 0x80deb1fe3b1696b1ULL, 0x9bdc06a725c71235ULL, 0xc19bf174cf692694ULL,
        0xe49b69c19ef14ad2ULL, 0xefbe4786384f25e3ULL, 0x0fc19dc68b8cd5b5ULL, 0x240ca1cc77ac9c65ULL,
        0x2de92c6f592b0275ULL, 0x4a7484aa6ea6e483ULL, 0x5cb0a9dcbd41fbd4ULL, 0x76f988da831153b5ULL,
        0x983e5152ee66dfabULL, 0xa831c66d2db43210ULL, 0xb00327c898fb213fULL, 0xbf597fc7beef0ee4ULL,
        0xc6e00bf33da88fc2ULL, 0xd5a79147930aa725ULL, 0x06ca6351e003826fULL, 0x142929670a0e6e70ULL,
        0x27b70a8546d22ffcULL, 0x2e1b21385c26c926ULL, 0x4d2c6dfc5ac42aedULL, 0x53380d139d95b3dfULL,
        0x650a73548baf63deULL, 0x766a0abb3c77b2a8ULL, 0x81c2c92e47edaee6ULL, 0x92722c851482353bULL,
        0xa2bfe8a14cf10364ULL, 0xa81a664bbc423001ULL, 0xc24b8b70d0f89791ULL, 0xc76c51a30654be30ULL,
        0xd192e819d6ef5218ULL, 0xd69906245565a910ULL, 0xf40e35855771202aULL, 0x106aa07032bbd1b8ULL,
        0x19a4c116b8d2d0c8ULL, 0x1e376c085141ab53ULL, 0x2748774cdf8eeb99ULL, 0x34b0bcb5e19b48a8ULL,
        0x391c0cb3c5c95a63ULL, 0x4ed8aa4ae3418acbULL, 0x5b9cca4f7763e373ULL, 0x682e6ff3d6b2b8a3ULL,
        0x748f82ee5defb2fcULL, 0x78a5636f43172f60ULL, 0x84c87814a1f0ab72ULL, 0x8cc702081a6439ecULL,
        0x90befffa23631e28ULL, 0xa4506cebde82bde9ULL, 0xbef9a3f7b2c67915ULL, 0xc67178f2e372532bULL,
        0xca273eceea26619cULL, 0xd186b8c721c0c207ULL, 0xeada7dd6cde0eb1eULL, 0xf57d4f7fee6ed178ULL,
        0x06f067aa72176fbaULL, 0x0a637dc5a2c898a6ULL, 0x113f9804bef90daeULL, 0x1b710b35131c471bULL,
        0x28db77f523047d84ULL, 0x32caab7b40c72493ULL, 0x3c9ebe0a15c9bebcULL, 0x431d67c49c100d4cULL,
        0x4cc5d4becb3e42b6ULL, 0x597f299cfc657e2aULL, 0x5fcb6fab3ad6faecULL, 0x6c44198c4a475817ULL
    };
    uint64_t H[8] = {
        0x6a09e667f3bcc908ULL, 0xbb67ae8584caa73bULL, 0x3c6ef372fe94f82bULL, 0xa54ff53a5f1d36f1ULL,
        0x510e527fade682d1ULL, 0x9b05688c2b3e6c1fULL, 0x1f83d9abfb41bd6bULL, 0x5be0cd19137e2179ULL
    };
    size_t rem = (len + 1u) % 128u;
    size_t pad = (rem <= 112u) ? (112u - rem) : (240u - rem);
    size_t total = len + 1u + pad + 16u;
    uint8_t* buf = (uint8_t*)calloc(1u, total);
    if (!buf) {
        memset(out, 0, 64u);
        return;
    }
    if (len > 0u && data) memcpy(buf, data, len);
    buf[len] = 0x80u;
    uint64_t bit_lo = (uint64_t)len * 8ULL;
    uint64_t bit_hi = (uint64_t)(len >> 61);
    for (int i = 0; i < 8; ++i) {
        buf[total - 16u + (size_t)i] = (uint8_t)(bit_hi >> (56 - 8 * i));
        buf[total - 8u + (size_t)i] = (uint8_t)(bit_lo >> (56 - 8 * i));
    }
    for (size_t off = 0; off < total; off += 128u) {
        uint64_t w[80];
        for (int i = 0; i < 16; ++i) {
            uint64_t v = 0;
            for (int b = 0; b < 8; ++b) v = (v << 8) | (uint64_t)buf[off + (size_t)(i * 8 + b)];
            w[i] = v;
        }
        for (int i = 16; i < 80; ++i) {
            uint64_t s0 = mulk_rotr64(w[i - 15], 1u) ^ mulk_rotr64(w[i - 15], 8u) ^ (w[i - 15] >> 7);
            uint64_t s1 = mulk_rotr64(w[i - 2], 19u) ^ mulk_rotr64(w[i - 2], 61u) ^ (w[i - 2] >> 6);
            w[i] = w[i - 16] + s0 + w[i - 7] + s1;
        }
        uint64_t a = H[0], b = H[1], c = H[2], d = H[3], e = H[4], f = H[5], g = H[6], h = H[7];
        for (int i = 0; i < 80; ++i) {
            uint64_t s1 = mulk_rotr64(e, 14u) ^ mulk_rotr64(e, 18u) ^ mulk_rotr64(e, 41u);
            uint64_t ch = (e & f) ^ ((~e) & g);
            uint64_t t1 = h + s1 + ch + K[i] + w[i];
            uint64_t s0 = mulk_rotr64(a, 28u) ^ mulk_rotr64(a, 34u) ^ mulk_rotr64(a, 39u);
            uint64_t maj = (a & b) ^ (a & c) ^ (b & c);
            uint64_t t2 = s0 + maj;
            h = g; g = f; f = e; e = d + t1;
            d = c; c = b; b = a; a = t1 + t2;
        }
        H[0] += a; H[1] += b; H[2] += c; H[3] += d;
        H[4] += e; H[5] += f; H[6] += g; H[7] += h;
    }
    free(buf);
    for (int i = 0; i < 8; ++i) {
        for (int b = 0; b < 8; ++b) out[i * 8 + b] = (uint8_t)(H[i] >> (56 - 8 * b));
    }
}

typedef int64_t MulkEdFe[16];
typedef struct {
    MulkEdFe x, y, z, t;
} MulkEdPt;

static inline int64_t mulk_sar_bits(int64_t v, unsigned bits) {
    return (v >= 0) ? (int64_t)((uint64_t)v >> bits)
                    : -(int64_t)(((~(uint64_t)v) >> bits) + 1ULL);
}

static inline int64_t mulk_sar16(int64_t v) {
    return mulk_sar_bits(v, 16u);
}

static inline void mulk_ed_car25519(MulkEdFe o) {
    for (int i = 0; i < 16; ++i) {
        o[i] += (1LL << 16);
        int64_t c = mulk_sar_bits(o[i], 16u);
        int nxt = (i < 15) ? (i + 1) : 0;
        o[nxt] += (c - 1LL) + (i == 15 ? 37LL * (c - 1LL) : 0LL);
        o[i] -= c * 65536LL;
    }
}

static inline void mulk_ed_sel25519(MulkEdFe p, MulkEdFe q, int64_t b) {
    uint64_t c = ~(uint64_t)(b - 1LL);
    for (int i = 0; i < 16; ++i) {
        uint64_t t = c & ((uint64_t)p[i] ^ (uint64_t)q[i]);
        p[i] = (int64_t)((uint64_t)p[i] ^ t);
        q[i] = (int64_t)((uint64_t)q[i] ^ t);
    }
}

static inline void mulk_ed_fe_add(MulkEdFe o, const MulkEdFe a, const MulkEdFe b) {
    for (int i = 0; i < 16; ++i) o[i] = a[i] + b[i];
}
static inline void mulk_ed_fe_sub(MulkEdFe o, const MulkEdFe a, const MulkEdFe b) {
    for (int i = 0; i < 16; ++i) o[i] = a[i] - b[i];
}
static inline void mulk_ed_fe_mul(MulkEdFe o, const MulkEdFe a, const MulkEdFe b) {
    int64_t t[31];
    memset(t, 0, sizeof(t));
    for (int i = 0; i < 16; ++i)
        for (int j = 0; j < 16; ++j)
            t[i + j] += a[i] * b[j];
    for (int i = 0; i < 15; ++i) t[i] += 38LL * t[i + 16];
    for (int i = 0; i < 16; ++i) o[i] = t[i];
    mulk_ed_car25519(o);
    mulk_ed_car25519(o);
}
static inline void mulk_ed_fe_sq(MulkEdFe o, const MulkEdFe a) { mulk_ed_fe_mul(o, a, a); }
static inline void mulk_ed_fe_inv(MulkEdFe o, const MulkEdFe a) {
    MulkEdFe c;
    memcpy(c, a, sizeof(MulkEdFe));
    for (int i = 253; i >= 0; --i) {
        mulk_ed_fe_sq(c, c);
        if (i != 2 && i != 4) mulk_ed_fe_mul(c, c, a);
    }
    memcpy(o, c, sizeof(MulkEdFe));
}
static inline void mulk_ed_fe_pow2523(MulkEdFe o, const MulkEdFe a) {
    MulkEdFe c;
    memcpy(c, a, sizeof(MulkEdFe));
    for (int i = 250; i >= 0; --i) {
        mulk_ed_fe_sq(c, c);
        if (i != 1) mulk_ed_fe_mul(c, c, a);
    }
    memcpy(o, c, sizeof(MulkEdFe));
}
static inline void mulk_ed_fe_pack(uint8_t o[32], const MulkEdFe n) {
    MulkEdFe t, m;
    memcpy(t, n, sizeof(MulkEdFe));
    mulk_ed_car25519(t); mulk_ed_car25519(t); mulk_ed_car25519(t);
    for (int k = 0; k < 2; ++k) {
        m[0] = t[0] - 0xffed;
        for (int i = 1; i < 15; ++i) {
            m[i] = t[i] - 0xffff - (mulk_sar16(m[i - 1]) & 1LL);
            m[i - 1] &= 0xffff;
        }
        m[15] = t[15] - 0x7fff - (mulk_sar16(m[14]) & 1LL);
        int64_t b = mulk_sar16(m[15]) & 1LL;
        m[14] &= 0xffff;
        mulk_ed_sel25519(t, m, 1LL - b);
    }
    for (int i = 0; i < 16; ++i) {
        o[2 * i] = (uint8_t)(t[i] & 0xff);
        o[2 * i + 1] = (uint8_t)((t[i] >> 8) & 0xff);
    }
}
static inline void mulk_ed_fe_unpack(MulkEdFe o, const uint8_t n[32]) {
    for (int i = 0; i < 16; ++i) o[i] = (int64_t)n[2 * i] + ((int64_t)n[2 * i + 1] << 8);
    o[15] &= 0x7fff;
}
static inline uint8_t mulk_ed_par25519(const MulkEdFe a) {
    uint8_t d[32];
    mulk_ed_fe_pack(d, a);
    return (uint8_t)(d[0] & 1u);
}

static inline void mulk_ed_pt_add(MulkEdPt* p, const MulkEdPt* q) {
    static const MulkEdFe D2 = {
        0xf159, 0x26b2, 0x9b94, 0xebd6, 0xb156, 0x8283, 0x149a, 0x00e0,
        0xd130, 0xeef3, 0x80f2, 0x198e, 0xfce7, 0x56df, 0xd9dc, 0x2406
    };
    MulkEdFe a, b, c, d, e, f, g, h, t;
    mulk_ed_fe_sub(a, p->y, p->x); mulk_ed_fe_sub(t, q->y, q->x); mulk_ed_fe_mul(a, a, t);
    mulk_ed_fe_add(b, p->x, p->y); mulk_ed_fe_add(t, q->x, q->y); mulk_ed_fe_mul(b, b, t);
    mulk_ed_fe_mul(c, p->t, q->t); mulk_ed_fe_mul(c, c, D2);
    mulk_ed_fe_mul(d, p->z, q->z); mulk_ed_fe_add(d, d, d);
    mulk_ed_fe_sub(e, b, a); mulk_ed_fe_sub(f, d, c);
    mulk_ed_fe_add(g, d, c); mulk_ed_fe_add(h, b, a);
    mulk_ed_fe_mul(p->x, e, f); mulk_ed_fe_mul(p->y, h, g);
    mulk_ed_fe_mul(p->z, g, f); mulk_ed_fe_mul(p->t, e, h);
}

static inline void mulk_ed_pt_cswap(MulkEdPt* p, MulkEdPt* q, int64_t b) {
    mulk_ed_sel25519(p->x, q->x, b); mulk_ed_sel25519(p->y, q->y, b);
    mulk_ed_sel25519(p->z, q->z, b); mulk_ed_sel25519(p->t, q->t, b);
}

static inline void mulk_ed_scalarmult(MulkEdPt* out, const MulkEdPt* q, const uint8_t s[32]) {
    MulkEdPt p, qw;
    memset(&p, 0, sizeof(p));
    p.y[0] = 1; p.z[0] = 1;
    qw = *q;
    for (int i = 255; i >= 0; --i) {
        int64_t b = (int64_t)((s[i / 8] >> (i & 7)) & 1u);
        mulk_ed_pt_cswap(&p, &qw, b);
        mulk_ed_pt_add(&qw, &p);
        MulkEdPt pc = p;
        mulk_ed_pt_add(&p, &pc);
        mulk_ed_pt_cswap(&p, &qw, b);
    }
    *out = p;
}

static inline void mulk_ed_scalarbase(MulkEdPt* out, const uint8_t s[32]) {
    static const MulkEdFe BX = {
        0xd51a, 0x8f25, 0x2d60, 0xc956, 0xa7b2, 0x9525, 0xc760, 0x692c,
        0xdc5c, 0xfdd6, 0xe231, 0xc0a4, 0x53fe, 0xcd6e, 0x36d3, 0x2169
    };
    static const MulkEdFe BY = {
        0x6658, 0x6666, 0x6666, 0x6666, 0x6666, 0x6666, 0x6666, 0x6666,
        0x6666, 0x6666, 0x6666, 0x6666, 0x6666, 0x6666, 0x6666, 0x6666
    };
    MulkEdPt base;
    memcpy(base.x, BX, sizeof(MulkEdFe));
    memcpy(base.y, BY, sizeof(MulkEdFe));
    memset(base.z, 0, sizeof(MulkEdFe)); base.z[0] = 1;
    mulk_ed_fe_mul(base.t, BX, BY);
    mulk_ed_scalarmult(out, &base, s);
}

static inline void mulk_ed_pack_pt(uint8_t r[32], const MulkEdPt* p) {
    MulkEdFe zi, tx, ty;
    mulk_ed_fe_inv(zi, p->z);
    mulk_ed_fe_mul(tx, p->x, zi);
    mulk_ed_fe_mul(ty, p->y, zi);
    mulk_ed_fe_pack(r, ty);
    r[31] ^= (uint8_t)(mulk_ed_par25519(tx) << 7);
}

static inline bool mulk_ed_unpack_pt(MulkEdPt* r, const uint8_t p[32]) {
    static const MulkEdFe ONE = {1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0};
    static const MulkEdFe D = {
        0x78a3, 0x1359, 0x4dca, 0x75eb, 0xd8ab, 0x4141, 0x0a4d, 0x0070,
        0xe898, 0x7779, 0x4079, 0x8cc7, 0xfe73, 0x2b6f, 0x6cee, 0x5203
    };
    static const MulkEdFe I_SQRT = {
        0xa0b0, 0x4a0e, 0x1b27, 0xc4ee, 0xe478, 0xad2f, 0x1806, 0x2f43,
        0xd7a7, 0x3dfb, 0x0099, 0x2b4d, 0xdf0b, 0x4fc1, 0x2480, 0x2b83
    };
    static const MulkEdFe ZERO = {0};
    MulkEdFe y2, num, den, den2, den3, den4, den7, num_den3, num_den7, x, vxx, px;
    uint8_t b1[32], b2[32];
    mulk_ed_fe_unpack(r->y, p);
    mulk_ed_fe_sq(y2, r->y);
    mulk_ed_fe_sub(num, y2, ONE);
    mulk_ed_fe_mul(den, D, y2);
    mulk_ed_fe_add(den, den, ONE);
    mulk_ed_fe_sq(den2, den);
    mulk_ed_fe_mul(den3, den2, den);
    mulk_ed_fe_sq(den4, den2);
    mulk_ed_fe_mul(den7, den4, den3);
    mulk_ed_fe_mul(num_den3, num, den3);
    mulk_ed_fe_mul(num_den7, num, den7);
    mulk_ed_fe_pow2523(px, num_den7);
    mulk_ed_fe_mul(x, num_den3, px);
    mulk_ed_fe_sq(vxx, x);
    mulk_ed_fe_mul(vxx, vxx, den);
    mulk_ed_fe_pack(b1, vxx); mulk_ed_fe_pack(b2, num);
    if (memcmp(b1, b2, 32u) != 0) {
        mulk_ed_fe_mul(x, x, I_SQRT);
        mulk_ed_fe_sq(vxx, x);
        mulk_ed_fe_mul(vxx, vxx, den);
        mulk_ed_fe_pack(b1, vxx);
        if (memcmp(b1, b2, 32u) != 0) return false;
    }
    if (mulk_ed_par25519(x) != (uint8_t)(p[31] >> 7)) mulk_ed_fe_sub(x, ZERO, x);
    memcpy(r->x, x, sizeof(MulkEdFe));
    memcpy(r->z, ONE, sizeof(MulkEdFe));
    mulk_ed_fe_mul(r->t, x, r->y);
    return true;
}

static inline void mulk_ed_mod_l(uint8_t r[32], int64_t x[64]) {
    static const int64_t L[32] = {
        0xed,0xd3,0xf5,0x5c,0x1a,0x63,0x12,0x58,0xd6,0x9c,0xf7,0xa2,0xde,0xf9,0xde,0x14,
        0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0x10
    };
    for (int i = 63; i >= 32; --i) {
        int64_t carry = 0;
        for (int j = i - 32; j < i - 12; ++j) {
            x[j] += carry - 16LL * x[i] * L[j - (i - 32)];
            int64_t v = x[j] + 128LL;
            carry = mulk_sar_bits(v, 8u);
            x[j] -= carry * 256LL;
        }
        x[i - 12] += carry;
        x[i] = 0;
    }
    int64_t carry = 0;
    for (int j = 0; j < 32; ++j) {
        x[j] += carry - mulk_sar_bits(x[31], 4u) * L[j];
        carry = mulk_sar_bits(x[j], 8u);
        x[j] &= 255;
    }
    for (int j = 0; j < 32; ++j) x[j] -= carry * L[j];
    for (int i = 0; i < 32; ++i) {
        x[i + 1] += mulk_sar_bits(x[i], 8u);
        r[i] = (uint8_t)(x[i] & 255);
    }
}

static inline void mulk_ed_reduce(uint8_t r[64]) {
    int64_t x[64];
    for (int i = 0; i < 64; ++i) { x[i] = (int64_t)r[i]; r[i] = 0; }
    mulk_ed_mod_l(r, x);
}

static inline void mulk_ed_pk_bytes(const uint8_t seed[32], uint8_t pk[32]) {
    uint8_t h[64]; MulkEdPt pt;
    mulk_sha512(seed, 32u, h);
    h[0] &= 248u; h[31] = (uint8_t)((h[31] & 127u) | 64u);
    mulk_ed_scalarbase(&pt, h);
    mulk_ed_pack_pt(pk, &pt);
}

static inline void mulk_ed_sign_bytes(const uint8_t seed[32], const uint8_t* msg, size_t mlen, uint8_t sig[64]) {
    uint8_t h[64], pk[32], rh[64], kh[64], rpt[32];
    MulkEdPt pt;
    mulk_sha512(seed, 32u, h);
    h[0] &= 248u; h[31] = (uint8_t)((h[31] & 127u) | 64u);
    mulk_ed_scalarbase(&pt, h);
    mulk_ed_pack_pt(pk, &pt);
    uint8_t* tmp = (uint8_t*)malloc(64u + mlen);
    if (!tmp) { memset(sig, 0, 64u); return; }
    memcpy(tmp, h + 32, 32u);
    if (mlen > 0u && msg) memcpy(tmp + 32u, msg, mlen);
    mulk_sha512(tmp, 32u + mlen, rh);
    mulk_ed_reduce(rh);
    mulk_ed_scalarbase(&pt, rh);
    mulk_ed_pack_pt(rpt, &pt);
    memcpy(tmp, rpt, 32u);
    memcpy(tmp + 32u, pk, 32u);
    if (mlen > 0u && msg) memcpy(tmp + 64u, msg, mlen);
    mulk_sha512(tmp, 64u + mlen, kh);
    free(tmp);
    mulk_ed_reduce(kh);
    int64_t x[64];
    for (int i = 0; i < 64; ++i) x[i] = (i < 32) ? (int64_t)rh[i] : 0;
    for (int i = 0; i < 32; ++i)
        for (int j = 0; j < 32; ++j)
            x[i + j] += (int64_t)kh[i] * (int64_t)h[j];
    memcpy(sig, rpt, 32u);
    mulk_ed_mod_l(sig + 32, x);
}

static inline bool mulk_ed_verify_bytes(const uint8_t pk[32], const uint8_t* msg, size_t mlen, const uint8_t sig[64]) {
    static const uint8_t L[32] = {
        0xed,0xd3,0xf5,0x5c,0x1a,0x63,0x12,0x58,0xd6,0x9c,0xf7,0xa2,0xde,0xf9,0xde,0x14,
        0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0x10
    };
    MulkEdPt ap, sb, neg_a, neg_ka;
    if (!mulk_ed_unpack_pt(&ap, pk)) return false;
    for (int i = 31; i >= 0; --i) {
        if (sig[32 + i] < L[i]) break;
        if (sig[32 + i] > L[i] || i == 0) return false;
    }
    uint8_t* tmp = (uint8_t*)malloc(64u + mlen);
    if (!tmp) return false;
    memcpy(tmp, sig, 32u);
    memcpy(tmp + 32u, pk, 32u);
    if (mlen > 0u && msg) memcpy(tmp + 64u, msg, mlen);
    uint8_t kh[64];
    mulk_sha512(tmp, 64u + mlen, kh);
    free(tmp);
    mulk_ed_reduce(kh);
    mulk_ed_scalarbase(&sb, sig + 32);
    neg_a = ap;
    static const MulkEdFe ZERO = {0};
    mulk_ed_fe_sub(neg_a.x, ZERO, neg_a.x);
    mulk_ed_fe_sub(neg_a.t, ZERO, neg_a.t);
    mulk_ed_scalarmult(&neg_ka, &neg_a, kh);
    mulk_ed_pt_add(&sb, &neg_ka);
    uint8_t chk[32];
    mulk_ed_pack_pt(chk, &sb);
    return memcmp(chk, sig, 32u) == 0;
}

static inline char* mulk_ed_to_hex(const uint8_t* buf, size_t n) {
    static const char hx[] = "0123456789abcdef";
    char* out = (char*)malloc(n * 2u + 1u);
    if (!out) return "";
    for (size_t i = 0; i < n; ++i) {
        out[2u * i] = hx[(buf[i] >> 4) & 0xf];
        out[2u * i + 1u] = hx[buf[i] & 0xf];
    }
    out[n * 2u] = '\0';
    return out;
}

static inline bool mulk_ed_from_hex_fixed(const char* hex, uint8_t* out, size_t need) {
    if (!hex) return false;
    size_t n = 0u;
    for (const char* p = hex; *p; ++p) {
        char c = *p;
        if (c == ' ' || c == '\n' || c == '\r' || c == '\t') continue;
        int hi = (c >= '0' && c <= '9') ? (c - '0')
               : (c >= 'a' && c <= 'f') ? (c - 'a' + 10)
               : (c >= 'A' && c <= 'F') ? (c - 'A' + 10) : -1;
        char c2 = p[1];
        int lo = (c2 >= '0' && c2 <= '9') ? (c2 - '0')
               : (c2 >= 'a' && c2 <= 'f') ? (c2 - 'a' + 10)
               : (c2 >= 'A' && c2 <= 'F') ? (c2 - 'A' + 10) : -1;
        if (hi < 0 || lo < 0 || n >= need) return false;
        out[n++] = (uint8_t)((hi << 4) | lo);
        ++p;
    }
    return n == need;
}

MULK_ED_UNUSED static inline const char* mulk_sha256_file_hex(const char* path) {
    if (!path || !*path) return "";
    FILE* f = fopen(path, "rb");
    if (!f) return "";
    MulkSha256Ctx ctx;
    mulk_sha256_init(&ctx);
    uint8_t chunk[8192];
    size_t nr = 0u;
    while ((nr = fread(chunk, 1u, sizeof(chunk), f)) > 0u) {
        mulk_sha256_update(&ctx, chunk, nr);
    }
    fclose(f);
    uint8_t dig[32];
    mulk_sha256_final(&ctx, dig);
    return mulk_ed_to_hex(dig, 32u);
}

MULK_ED_UNUSED static inline int64_t mulk_ed25519_keygen_files(const char* prefix) {
    if (!prefix || !*prefix) return 1;
    uint8_t seed[32];
    FILE* rf = fopen("/dev/urandom", "rb");
    if (!rf) return 1;
    size_t rd = fread(seed, 1u, 32u, rf);
    fclose(rf);
    if (rd != 32u) return 1;
    uint8_t pk[32];
    mulk_ed_pk_bytes(seed, pk);
    char* kp = (char*)malloc(strlen(prefix) + 8u);
    char* pp = (char*)malloc(strlen(prefix) + 8u);
    if (!kp || !pp) { free(kp); free(pp); return 1; }
    sprintf(kp, "%s.key", prefix);
    sprintf(pp, "%s.pub", prefix);
    char* sk_hx = mulk_ed_to_hex(seed, 32u);
    char* pk_hx = mulk_ed_to_hex(pk, 32u);
    FILE* fk = fopen(kp, "w");
    FILE* fp = fopen(pp, "w");
    int rc = 0;
    if (!fk || !fp) rc = 1;
    if (fk) { fprintf(fk, "%s\n", sk_hx); fclose(fk); }
    if (fp) { fprintf(fp, "%s\n", pk_hx); fclose(fp); }
    free(kp); free(pp);
    return rc;
}

MULK_ED_UNUSED static inline const char* mulk_ed25519_pub_from_keyfile(const char* key_path) {
    FILE* f = (key_path && *key_path) ? fopen(key_path, "r") : NULL;
    if (!f) return "";
    char buf[160];
    size_t nr = fread(buf, 1u, sizeof(buf) - 1u, f);
    fclose(f);
    buf[nr] = '\0';
    uint8_t seed[32], pk[32];
    if (!mulk_ed_from_hex_fixed(buf, seed, 32u)) return "";
    mulk_ed_pk_bytes(seed, pk);
    return mulk_ed_to_hex(pk, 32u);
}

MULK_ED_UNUSED static inline const char* mulk_ed25519_sign_msg(const char* key_path, const char* msg) {
    FILE* f = (key_path && *key_path) ? fopen(key_path, "r") : NULL;
    if (!f) return "";
    char buf[160];
    size_t nr = fread(buf, 1u, sizeof(buf) - 1u, f);
    fclose(f);
    buf[nr] = '\0';
    uint8_t seed[32], sig[64];
    if (!mulk_ed_from_hex_fixed(buf, seed, 32u)) return "";
    mulk_ed_sign_bytes(seed, (const uint8_t*)(msg ? msg : ""), msg ? strlen(msg) : 0u, sig);
    return mulk_ed_to_hex(sig, 64u);
}

MULK_ED_UNUSED static inline bool mulk_ed25519_verify_hex(const char* pub_hex, const char* msg, const char* sig_hex) {
    uint8_t pk[32], sig[64];
    if (!mulk_ed_from_hex_fixed(pub_hex, pk, 32u)) return false;
    if (!mulk_ed_from_hex_fixed(sig_hex, sig, 64u)) return false;
    return mulk_ed_verify_bytes(pk, (const uint8_t*)(msg ? msg : ""), msg ? strlen(msg) : 0u, sig);
}

#ifndef MULK_NO_HEAP
MULK_ED_UNUSED static inline bool mulk_ed25519_verify_file_hex(const char* pub_hex, const char* path, const char* sig_hex) {
    uint8_t pk[32], sig[64];
    if (!path || !mulk_ed_from_hex_fixed(pub_hex, pk, 32u) || !mulk_ed_from_hex_fixed(sig_hex, sig, 64u)) return false;
    FILE* f = fopen(path, "rb");
    if (!f) return false;
    if (fseek(f, 0, SEEK_END) != 0) {
        fclose(f);
        return false;
    }
    long sz = ftell(f);
    if (sz < 0) {
        fclose(f);
        return false;
    }
    rewind(f);
    size_t n = (size_t)sz;
    uint8_t* buf = (uint8_t*)malloc(n > 0 ? n : 1u);
    if (!buf) {
        fclose(f);
        return false;
    }
    size_t got = n > 0 ? fread(buf, 1u, n, f) : 0u;
    fclose(f);
    bool ok = (got == n) && mulk_ed_verify_bytes(pk, buf, n, sig);
    free(buf);
    return ok;
}
#endif

#endif // MULK_ED25519_RT_H
