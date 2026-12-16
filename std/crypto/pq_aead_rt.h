// std/crypto/pq_aead_rt.h
// @mulk-wcet-ns: 2500
// Zero-heap RFC 8439 ChaCha20-Poly1305 AEAD, RFC 7748 X25519 Curve25519 & Lattice NTT primitives
#ifndef MULK_PQ_AEAD_RT_H
#define MULK_PQ_AEAD_RT_H

#include "std/crypto/sha256_rt.h"
#include <stdatomic.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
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
#define MULK_PQ_UNUSED __attribute__((unused))
#else
#define MULK_PQ_UNUSED
#endif

#ifndef MULK_BYTES_DEFINED
#define MULK_BYTES_DEFINED 1
typedef struct MulkBytes { uint8_t* data; int64_t len; int64_t cap; } MulkBytes;
#endif

#define MULK_ROTL32(v, n) (((v) << (n)) | ((v) >> (32u - (n))))
#define MULK_QR(a, b, c, d) \
    do {                    \
        a += b; d ^= a; d = MULK_ROTL32(d, 16u); \
        c += d; b ^= c; b = MULK_ROTL32(b, 12u); \
        a += b; d ^= a; d = MULK_ROTL32(d, 8u);  \
        c += d; b ^= c; b = MULK_ROTL32(b, 7u);  \
    } while (0)

MULK_PQ_UNUSED static inline uint32_t mulk_load_le32(const uint8_t* p) {
    return (uint32_t)p[0] | ((uint32_t)p[1] << 8) | ((uint32_t)p[2] << 16) | ((uint32_t)p[3] << 24);
}

MULK_PQ_UNUSED static inline void mulk_store_le32(uint8_t* p, uint32_t v) {
    p[0] = (uint8_t)(v & 0xffu);
    p[1] = (uint8_t)((v >> 8) & 0xffu);
    p[2] = (uint8_t)((v >> 16) & 0xffu);
    p[3] = (uint8_t)((v >> 24) & 0xffu);
}

MULK_PQ_UNUSED static inline void mulk_store_le64(uint8_t* p, uint64_t v) {
    for (int i = 0; i < 8; ++i) p[i] = (uint8_t)((v >> (i * 8)) & 0xffu);
}

MULK_PQ_UNUSED static inline void mulk_chacha20_block(
    const uint8_t key[32], uint32_t counter, const uint8_t nonce[12], uint8_t out[64]
) {
    uint32_t x[16];
    x[0] = 0x61707865u; x[1] = 0x3320646eu; x[2] = 0x79622d32u; x[3] = 0x6b206574u;
    for (int i = 0; i < 8; ++i) x[4 + i] = mulk_load_le32(key + i * 4);
    x[12] = counter;
    for (int i = 0; i < 3; ++i) x[13 + i] = mulk_load_le32(nonce + i * 4);

    uint32_t s[16];
    memcpy(s, x, sizeof(x));
    for (int r = 0; r < 10; ++r) {
        MULK_QR(s[0], s[4], s[8], s[12]);
        MULK_QR(s[1], s[5], s[9], s[13]);
        MULK_QR(s[2], s[6], s[10], s[14]);
        MULK_QR(s[3], s[7], s[11], s[15]);
        MULK_QR(s[0], s[5], s[10], s[15]);
        MULK_QR(s[1], s[6], s[11], s[12]);
        MULK_QR(s[2], s[7], s[8], s[13]);
        MULK_QR(s[3], s[4], s[9], s[14]);
    }
    for (int i = 0; i < 16; ++i) mulk_store_le32(out + i * 4, s[i] + x[i]);
}

MULK_PQ_UNUSED static inline void mulk_hchacha20(
    const uint8_t key[32], const uint8_t nonce16[16], uint8_t out_subkey[32]
) {
    uint32_t s[16];
    s[0] = 0x61707865u; s[1] = 0x3320646eu; s[2] = 0x79622d32u; s[3] = 0x6b206574u;
    for (int i = 0; i < 8; ++i) s[4 + i] = mulk_load_le32(key + i * 4);
    for (int i = 0; i < 4; ++i) s[12 + i] = mulk_load_le32(nonce16 + i * 4);
    for (int r = 0; r < 10; ++r) {
        MULK_QR(s[0], s[4], s[8], s[12]);
        MULK_QR(s[1], s[5], s[9], s[13]);
        MULK_QR(s[2], s[6], s[10], s[14]);
        MULK_QR(s[3], s[7], s[11], s[15]);
        MULK_QR(s[0], s[5], s[10], s[15]);
        MULK_QR(s[1], s[6], s[11], s[12]);
        MULK_QR(s[2], s[7], s[8], s[13]);
        MULK_QR(s[3], s[4], s[9], s[14]);
    }
    for (int i = 0; i < 4; ++i) mulk_store_le32(out_subkey + i * 4, s[i]);
    for (int i = 0; i < 4; ++i) mulk_store_le32(out_subkey + 16 + i * 4, s[12 + i]);
}

MULK_PQ_UNUSED static inline void mulk_chacha20_xor(
    const uint8_t key[32], uint32_t counter, const uint8_t nonce[12],
    const uint8_t* in, uint8_t* out, size_t len
) {
    uint8_t blk[64];
    size_t off = 0;
    while (off < len) {
        mulk_chacha20_block(key, counter++, nonce, blk);
        size_t take = len - off;
        if (take > 64u) take = 64u;
        for (size_t i = 0; i < take; ++i) out[off + i] = in[off + i] ^ blk[i];
        off += take;
    }
}

/* RFC 8439 Poly1305 (5x26-bit limbs in pure ISO C17 uint64_t, zero extensions) */
typedef struct {
    uint32_t r[5];
    uint32_t h[5];
    uint32_t pad[4];
} MulkPoly1305Ctx;

MULK_PQ_UNUSED static inline void mulk_poly1305_init(MulkPoly1305Ctx* st, const uint8_t key[32]) {
    uint32_t t0 = mulk_load_le32(key + 0) & 0x0fffffffu;
    uint32_t t1 = mulk_load_le32(key + 4) & 0x0ffffffcu;
    uint32_t t2 = mulk_load_le32(key + 8) & 0x0ffffffcu;
    uint32_t t3 = mulk_load_le32(key + 12) & 0x0ffffffcu;
    st->r[0] = t0 & 0x3ffffffu;
    st->r[1] = ((t0 >> 26) | (t1 << 6)) & 0x3ffffffu;
    st->r[2] = ((t1 >> 20) | (t2 << 12)) & 0x3ffffffu;
    st->r[3] = ((t2 >> 14) | (t3 << 18)) & 0x3ffffffu;
    st->r[4] = (t3 >> 8) & 0x3ffffffu;
    for (int i = 0; i < 5; ++i) st->h[i] = 0;
    for (int i = 0; i < 4; ++i) st->pad[i] = mulk_load_le32(key + 16 + i * 4);
}

MULK_PQ_UNUSED static inline void mulk_poly1305_block(MulkPoly1305Ctx* st, const uint8_t* m, size_t len) {
    uint32_t hibit = (len == 16u) ? (1u << 24) : 0u;
    uint8_t tmp[16];
    memset(tmp, 0, sizeof(tmp));
    memcpy(tmp, m, len);
    if (len < 16u) tmp[len] = 1u;

    uint32_t b0 = mulk_load_le32(tmp + 0);
    uint32_t b1 = mulk_load_le32(tmp + 4);
    uint32_t b2 = mulk_load_le32(tmp + 8);
    uint32_t b3 = mulk_load_le32(tmp + 12);
    st->h[0] += b0 & 0x3ffffffu;
    st->h[1] += ((b0 >> 26) | (b1 << 6)) & 0x3ffffffu;
    st->h[2] += ((b1 >> 20) | (b2 << 12)) & 0x3ffffffu;
    st->h[3] += ((b2 >> 14) | (b3 << 18)) & 0x3ffffffu;
    st->h[4] += (b3 >> 8) | hibit;

    uint64_t r0 = st->r[0], r1 = st->r[1], r2 = st->r[2], r3 = st->r[3], r4 = st->r[4];
    uint64_t s1 = r1 * 5u, s2 = r2 * 5u, s3 = r3 * 5u, s4 = r4 * 5u;
    uint64_t h0 = st->h[0], h1 = st->h[1], h2 = st->h[2], h3 = st->h[3], h4 = st->h[4];
    uint64_t d0 = h0 * r0 + h1 * s4 + h2 * s3 + h3 * s2 + h4 * s1;
    uint64_t d1 = h0 * r1 + h1 * r0 + h2 * s4 + h3 * s3 + h4 * s2;
    uint64_t d2 = h0 * r2 + h1 * r1 + h2 * r0 + h3 * s4 + h4 * s3;
    uint64_t d3 = h0 * r3 + h1 * r2 + h2 * r1 + h3 * r0 + h4 * s4;
    uint64_t d4 = h0 * r4 + h1 * r3 + h2 * r2 + h3 * r1 + h4 * r0;

    uint32_t c;
    c = (uint32_t)(d0 >> 26); st->h[0] = (uint32_t)d0 & 0x3ffffffu; d1 += c;
    c = (uint32_t)(d1 >> 26); st->h[1] = (uint32_t)d1 & 0x3ffffffu; d2 += c;
    c = (uint32_t)(d2 >> 26); st->h[2] = (uint32_t)d2 & 0x3ffffffu; d3 += c;
    c = (uint32_t)(d3 >> 26); st->h[3] = (uint32_t)d3 & 0x3ffffffu; d4 += c;
    c = (uint32_t)(d4 >> 26); st->h[4] = (uint32_t)d4 & 0x3ffffffu; st->h[0] += c * 5u;
    c = st->h[0] >> 26; st->h[0] &= 0x3ffffffu; st->h[1] += c;
}

MULK_PQ_UNUSED static inline void mulk_poly1305_finish(MulkPoly1305Ctx* st, uint8_t tag[16]) {
    uint32_t h0 = st->h[0], h1 = st->h[1], h2 = st->h[2], h3 = st->h[3], h4 = st->h[4];
    uint32_t c = h1 >> 26; h1 &= 0x3ffffffu;
    h2 += c; c = h2 >> 26; h2 &= 0x3ffffffu;
    h3 += c; c = h3 >> 26; h3 &= 0x3ffffffu;
    h4 += c; c = h4 >> 26; h4 &= 0x3ffffffu;
    h0 += c * 5u; c = h0 >> 26; h0 &= 0x3ffffffu; h1 += c;

    uint32_t g0 = h0 + 5u; c = g0 >> 26; g0 &= 0x3ffffffu;
    uint32_t g1 = h1 + c; c = g1 >> 26; g1 &= 0x3ffffffu;
    uint32_t g2 = h2 + c; c = g2 >> 26; g2 &= 0x3ffffffu;
    uint32_t g3 = h3 + c; c = g3 >> 26; g3 &= 0x3ffffffu;
    uint32_t g4 = h4 + c - (1u << 26);
    uint32_t mask = (g4 >> 31) - 1u;
    g0 &= mask; g1 &= mask; g2 &= mask; g3 &= mask; g4 &= mask;
    mask = ~mask;
    h0 = (h0 & mask) | g0; h1 = (h1 & mask) | g1; h2 = (h2 & mask) | g2;
    h3 = (h3 & mask) | g3; h4 = (h4 & mask) | g4;

    h0 = h0 | (h1 << 26);
    h1 = (h1 >> 6) | (h2 << 20);
    h2 = (h2 >> 12) | (h3 << 14);
    h3 = (h3 >> 18) | (h4 << 8);

    uint64_t f = (uint64_t)h0 + st->pad[0]; h0 = (uint32_t)f;
    f = (uint64_t)h1 + st->pad[1] + (f >> 32); h1 = (uint32_t)f;
    f = (uint64_t)h2 + st->pad[2] + (f >> 32); h2 = (uint32_t)f;
    f = (uint64_t)h3 + st->pad[3] + (f >> 32); h3 = (uint32_t)f;
    mulk_store_le32(tag + 0, h0);
    mulk_store_le32(tag + 4, h1);
    mulk_store_le32(tag + 8, h2);
    mulk_store_le32(tag + 12, h3);
}

MULK_PQ_UNUSED static inline void mulk_chacha20_poly1305_aead_tag(
    const uint8_t poly_key[32], const uint8_t* aad, size_t aad_len,
    const uint8_t* ct, size_t ct_len, uint8_t tag[16]
) {
    MulkPoly1305Ctx st;
    mulk_poly1305_init(&st, poly_key);
    for (size_t off = 0; off < aad_len; off += 16u) {
        size_t chunk = (aad_len - off >= 16u) ? 16u : (aad_len - off);
        if (chunk == 16u) {
            mulk_poly1305_block(&st, aad + off, 16u);
        } else {
            uint8_t padded[16] = {0};
            memcpy(padded, aad + off, chunk);
            mulk_poly1305_block(&st, padded, 16u);
        }
    }
    for (size_t off = 0; off < ct_len; off += 16u) {
        size_t chunk = (ct_len - off >= 16u) ? 16u : (ct_len - off);
        if (chunk == 16u) {
            mulk_poly1305_block(&st, ct + off, 16u);
        } else {
            uint8_t padded[16] = {0};
            memcpy(padded, ct + off, chunk);
            mulk_poly1305_block(&st, padded, 16u);
        }
    }
    uint8_t lens[16];
    mulk_store_le64(lens, (uint64_t)aad_len);
    mulk_store_le64(lens + 8, (uint64_t)ct_len);
    mulk_poly1305_block(&st, lens, 16u);
    mulk_poly1305_finish(&st, tag);
}

MULK_PQ_UNUSED static inline bool mulk_chacha20_poly1305_seal(
    const uint8_t key[32], const uint8_t nonce[12], const uint8_t* aad, size_t aad_len,
    const uint8_t* pt, size_t len, uint8_t* ct_out, uint8_t tag_out[16]
) {
    uint8_t block0[64];
    mulk_chacha20_block(key, 0u, nonce, block0);
    if (len > 0) mulk_chacha20_xor(key, 1u, nonce, pt, ct_out, len);
    mulk_chacha20_poly1305_aead_tag(block0, aad, aad_len, ct_out, len, tag_out);
    return true;
}

MULK_PQ_UNUSED static inline bool mulk_chacha20_poly1305_open(
    const uint8_t key[32], const uint8_t nonce[12], const uint8_t* aad, size_t aad_len,
    const uint8_t* ct, size_t len, const uint8_t tag[16], uint8_t* pt_out
) {
    uint8_t block0[64], expected[16];
    mulk_chacha20_block(key, 0u, nonce, block0);
    mulk_chacha20_poly1305_aead_tag(block0, aad, aad_len, ct, len, expected);
    if (!mulk_ct_memeq(expected, tag, 16u)) return false;
    if (len > 0) mulk_chacha20_xor(key, 1u, nonce, ct, pt_out, len);
    return true;
}

MULK_PQ_UNUSED static inline int mulk_hex_nibble(char c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

MULK_PQ_UNUSED static inline bool mulk_hex_decode(const char* hex, uint8_t* out, size_t nbytes) {
    if (!hex || strlen(hex) != nbytes * 2u) return false;
    for (size_t i = 0; i < nbytes; ++i) {
        int hi = mulk_hex_nibble(hex[i * 2]);
        int lo = mulk_hex_nibble(hex[i * 2 + 1]);
        if (hi < 0 || lo < 0) return false;
        out[i] = (uint8_t)((hi << 4) | lo);
    }
    return true;
}

MULK_PQ_UNUSED static inline void mulk_hex_encode(const uint8_t* in, size_t nbytes, char* out) {
    static const char HEX[] = "0123456789abcdef";
    for (size_t i = 0; i < nbytes; ++i) {
        out[i * 2] = HEX[(in[i] >> 4) & 0xf];
        out[i * 2 + 1] = HEX[in[i] & 0xf];
    }
    out[nbytes * 2] = '\0';
}

/* Convenience string/hex AEAD seal & verify wrappers (`std.crypto`) */
MULK_PQ_UNUSED static inline const char* mulk_chacha20_seal_str(
    const char* key_str, const char* nonce_str, const char* plaintext
) {
    static char out_slots[4][4192];
    static _Atomic uint32_t out_slot_idx = 0;
    char* out_hex = out_slots[atomic_fetch_add_explicit(&out_slot_idx, 1u, memory_order_relaxed) & 3u];
    uint8_t key[32], nonce[12], pt[2048], ct[2048], tag[16];
    mulk_sha256((const uint8_t*)(key_str ? key_str : ""), key_str ? strlen(key_str) : 0u, key);
    uint8_t nhash[32];
    mulk_sha256((const uint8_t*)(nonce_str ? nonce_str : ""), nonce_str ? strlen(nonce_str) : 0u, nhash);
    memcpy(nonce, nhash, 12u);
    size_t plen = plaintext ? strlen(plaintext) : 0u;
    if (plen > sizeof(pt)) {
        fprintf(stderr, "panic: AEAD plaintext length %zu exceeds max %zu bytes\n", plen, sizeof(pt));
        exit(1);
    }
    if (plen > 0) memcpy(pt, plaintext, plen);
    mulk_chacha20_poly1305_seal(key, nonce, (const uint8_t*)"mulk", 4u, pt, plen, ct, tag);
    mulk_hex_encode(ct, plen, out_hex);
    mulk_hex_encode(tag, 16u, out_hex + plen * 2u);
    return out_hex;
}

MULK_PQ_UNUSED static inline bool mulk_chacha20_open_verify_str(
    const char* key_str, const char* nonce_str, const char* sealed_hex, const char* expected_pt
) {
    if (!sealed_hex || !expected_pt) return false;
    size_t hex_len = strlen(sealed_hex);
    if (hex_len < 32u || (hex_len % 2u) != 0) return false;
    size_t ct_len = (hex_len - 32u) / 2u;
    if (ct_len > 2048u) return false;
    uint8_t key[32], nonce[12], nhash[32], ct[2048], tag[16], pt[2048];
    mulk_sha256((const uint8_t*)(key_str ? key_str : ""), key_str ? strlen(key_str) : 0u, key);
    mulk_sha256((const uint8_t*)(nonce_str ? nonce_str : ""), nonce_str ? strlen(nonce_str) : 0u, nhash);
    memcpy(nonce, nhash, 12u);
    if (!mulk_hex_decode(sealed_hex + ct_len * 2u, tag, 16u)) return false;
    for (size_t i = 0; i < ct_len; ++i) {
        int hi = mulk_hex_nibble(sealed_hex[i * 2]);
        int lo = mulk_hex_nibble(sealed_hex[i * 2 + 1]);
        if (hi < 0 || lo < 0) return false;
        ct[i] = (uint8_t)((hi << 4) | lo);
    }
    if (!mulk_chacha20_poly1305_open(key, nonce, (const uint8_t*)"mulk", 4u, ct, ct_len, tag, pt)) {
        return false;
    }
    return ct_len == strlen(expected_pt) && mulk_ct_memeq(pt, expected_pt, ct_len);
}

/* Genuine constant-time RFC 7748 X25519 over GF(2^255 - 19) (TweetNaCl 16-limb Montgomery ladder) */
typedef int64_t mulk_gf25519[16];

MULK_PQ_UNUSED static inline void mulk_gf_carry(mulk_gf25519 o) {
    for (int i = 0; i < 16; ++i) {
        o[i] += 1LL << 16;
        int64_t c = o[i] >> 16;
        o[(i + 1) * (i < 15)] += c - 1LL + 37LL * (c - 1LL) * (i == 15);
        o[i] -= (int64_t)((uint64_t)c << 16);
    }
}

MULK_PQ_UNUSED static inline void mulk_gf_sel(mulk_gf25519 p, mulk_gf25519 q, int b) {
    int64_t c = ~(b - 1LL);
    for (int i = 0; i < 16; ++i) {
        int64_t t = c & (p[i] ^ q[i]);
        p[i] ^= t; q[i] ^= t;
    }
}

MULK_PQ_UNUSED static inline void mulk_gf_add(mulk_gf25519 o, const mulk_gf25519 a, const mulk_gf25519 b) {
    for (int i = 0; i < 16; ++i) o[i] = a[i] + b[i];
}
MULK_PQ_UNUSED static inline void mulk_gf_sub(mulk_gf25519 o, const mulk_gf25519 a, const mulk_gf25519 b) {
    for (int i = 0; i < 16; ++i) o[i] = a[i] - b[i];
}
MULK_PQ_UNUSED static inline void mulk_gf_mul(mulk_gf25519 o, const mulk_gf25519 a, const mulk_gf25519 b) {
    int64_t t[31] = {0};
    for (int i = 0; i < 16; ++i)
        for (int j = 0; j < 16; ++j) t[i + j] += a[i] * b[j];
    for (int i = 0; i < 15; ++i) t[i] += 38LL * t[i + 16];
    for (int i = 0; i < 16; ++i) o[i] = t[i];
    mulk_gf_carry(o); mulk_gf_carry(o);
}
MULK_PQ_UNUSED static inline void mulk_gf_sq(mulk_gf25519 o, const mulk_gf25519 a) { mulk_gf_mul(o, a, a); }
MULK_PQ_UNUSED static inline void mulk_gf_inv(mulk_gf25519 o, const mulk_gf25519 i) {
    mulk_gf25519 c;
    for (int a = 0; a < 16; ++a) c[a] = i[a];
    for (int a = 253; a >= 0; --a) {
        mulk_gf_sq(c, c);
        if (a != 2 && a != 4) mulk_gf_mul(c, c, i);
    }
    for (int a = 0; a < 16; ++a) o[a] = c[a];
}

MULK_PQ_UNUSED static inline void mulk_x25519(uint8_t q[32], const uint8_t n[32], const uint8_t p[32]) {
    uint8_t z[32];
    memcpy(z, n, 32u);
    z[0] &= 248u; z[31] &= 127u; z[31] |= 64u;
    mulk_gf25519 b = {1}, c = {0}, d = {1}, e, x, A = {0};
    A[0] = 0xdb41; A[1] = 1;
    for (int i = 0; i < 16; ++i) {
        x[i] = (int64_t)p[2 * i] + ((int64_t)p[2 * i + 1] << 8);
    }
    x[15] &= 0x7fff;
    /* RFC 7748 ladder: x2=b=1, z2=c=0, x3=d=x, z3=e=1 */
    memset(b, 0, sizeof(b)); b[0] = 1;
    memset(c, 0, sizeof(c));
    memcpy(d, x, sizeof(x));
    memset(e, 0, sizeof(e)); e[0] = 1;
    for (int i = 254; i >= 0; --i) {
        int r = (z[i >> 3] >> (i & 7)) & 1;
        mulk_gf_sel(b, d, r);
        mulk_gf_sel(c, e, r);
        mulk_gf25519 t0, t1, t2, t3, t4;
        mulk_gf_add(t0, b, c);       /* A = x2 + z2 */
        mulk_gf_sub(b, b, c);        /* B = x2 - z2 */
        mulk_gf_add(t1, d, e);       /* C = x3 + z3 */
        mulk_gf_sub(c, d, e);        /* D = x3 - z3 */
        mulk_gf_mul(d, t0, c);       /* DA = A * D */
        mulk_gf_mul(e, b, t1);       /* CB = B * C */
        mulk_gf_add(t2, d, e);
        mulk_gf_sub(t3, d, e);
        mulk_gf_sq(d, t2);           /* x3 = (DA + CB)^2 */
        mulk_gf_sq(t4, t3);
        mulk_gf_mul(e, t4, x);       /* z3 = x1 * (DA - CB)^2 */
        mulk_gf_sq(t2, t0);          /* AA = A^2 */
        mulk_gf_sq(t3, b);           /* BB = B^2 */
        mulk_gf_mul(b, t2, t3);      /* x2 = AA * BB */
        mulk_gf_sub(t4, t2, t3);     /* E = AA - BB */
        mulk_gf_mul(t0, t4, A);
        mulk_gf_add(t0, t0, t2);     /* E*a24 + AA */
        mulk_gf_mul(c, t4, t0);      /* z2 = E * (AA + a24*E) */
        mulk_gf_sel(b, d, r);
        mulk_gf_sel(c, e, r);
    }
    mulk_gf_inv(c, c);
    mulk_gf_mul(b, b, c);
    mulk_gf25519 m;
    mulk_gf_carry(b); mulk_gf_carry(b); mulk_gf_carry(b);
    for (int j = 0; j < 2; ++j) {
        m[0] = b[0] - 0xffed;
        for (int i = 1; i < 15; ++i) {
            m[i] = b[i] - 0xffff - ((m[i - 1] >> 16) & 1);
            m[i - 1] &= 0xffff;
        }
        m[15] = b[15] - 0x7fff - ((m[14] >> 16) & 1);
        int bit = (int)((m[15] >> 16) & 1);
        m[14] &= 0xffff;
        mulk_gf_sel(b, m, 1 - bit);
    }
    for (int i = 0; i < 16; ++i) {
        q[2 * i] = (uint8_t)(b[i] & 0xff);
        q[2 * i + 1] = (uint8_t)(b[i] >> 8);
    }
}

MULK_PQ_UNUSED static inline const char* mulk_x25519_shared_hex(const char* sk_hex, const char* pk_hex) {
    static char hex_slots[4][65];
    static size_t hex_slot_idx = 0;
    char* hex_out = hex_slots[hex_slot_idx];
    hex_slot_idx = (hex_slot_idx + 1u) % 4u;
    uint8_t sk[32], pk[32], shared[32];
    if (!mulk_hex_decode(sk_hex, sk, 32u)) return "";
    if (!pk_hex || !*pk_hex) {
        memset(pk, 0, 32u); pk[0] = 9u;
    } else if (!mulk_hex_decode(pk_hex, pk, 32u)) {
        return "";
    }
    mulk_x25519(shared, sk, pk);
    mulk_hex_encode(shared, 32u, hex_out);
    return hex_out;
}

/* Language `Sealed<T>` RFC 8439 XChaCha20-Poly1305 authenticated ciphertext+tag value */
#ifndef MULK_SEALED_DEFINED
#define MULK_SEALED_DEFINED 1
typedef struct MulkSealed {
    uint8_t nonce[24];
    uint8_t ct[512];
    uint8_t tag[16];
    uint16_t len;
    uint8_t kind; /* 0 = f64, 1 = i64, 2 = u64, 3 = bool, 4 = str */
    char hex[1120];
} MulkSealed;

MULK_PQ_UNUSED static _Atomic uint64_t mulk_aead_nonce_seq = 0;

MULK_PQ_UNUSED static inline void mulk_aead_os_entropy(uint8_t* out, size_t n) {
#if defined(__APPLE__) || defined(__FreeBSD__) || defined(__OpenBSD__) || defined(__NetBSD__)
    arc4random_buf(out, n);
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
    if (off == n) return;
    FILE* f = fopen("/dev/urandom", "rb");
    if (!f || fread(out, 1u, n, f) != n) {
        if (f) fclose(f);
        fprintf(stderr, "panic: AEAD OS entropy source unavailable\n");
        exit(1);
    }
    fclose(f);
#elif defined(_WIN32)
    typedef long (WINAPI *MulkBCryptGenRandomFn)(void*, unsigned char*, unsigned long, unsigned long);
    typedef unsigned char (WINAPI *MulkRtlGenRandomFn)(void*, unsigned long);
    HMODULE h_bc = LoadLibraryA("bcrypt.dll");
    if (h_bc) {
        MulkBCryptGenRandomFn bc_fn = (MulkBCryptGenRandomFn)(void*)(uintptr_t)GetProcAddress(h_bc, "BCryptGenRandom");
        long st = bc_fn ? bc_fn(NULL, out, (unsigned long)n, 0x00000002u) : -1;
        FreeLibrary(h_bc);
        if (st >= 0) return;
    }
    HMODULE h_adv = LoadLibraryA("advapi32.dll");
    if (h_adv) {
        MulkRtlGenRandomFn rtl_fn = (MulkRtlGenRandomFn)(void*)(uintptr_t)GetProcAddress(h_adv, "SystemFunction036");
        unsigned char ok = rtl_fn ? rtl_fn(out, (unsigned long)n) : 0;
        FreeLibrary(h_adv);
        if (ok) return;
    }
    fprintf(stderr, "panic: AEAD Windows CSPRNG unavailable\n");
    exit(1);
#elif defined(_POSIX_VERSION)
    FILE* f = fopen("/dev/urandom", "rb");
    if (!f || fread(out, 1u, n, f) != n) {
        if (f) fclose(f);
        fprintf(stderr, "panic: AEAD /dev/urandom unavailable\n");
        exit(1);
    }
    fclose(f);
#elif defined(MULK_HAL_BOOT_NONCE_HOOK)
    MULK_HAL_BOOT_NONCE_HOOK(out, n);
#else
#error "mulk AEAD requires OS CSPRNG (arc4random_buf/getrandom//dev/urandom) or MULK_HAL_BOOT_NONCE_HOOK"
#endif
}

MULK_PQ_UNUSED static inline void mulk_aead_next_nonce(uint8_t nonce[24]) {
    uint64_t seq = atomic_fetch_add_explicit(&mulk_aead_nonce_seq, 1ULL, memory_order_relaxed);
    mulk_aead_os_entropy(nonce, 16u);
    mulk_store_le64(nonce + 16, seq);
}

/* RFC 5869 HKDF-SHA256 Extract + Expand for string keys */
MULK_PQ_UNUSED static inline void mulk_aead_derive_key_str(const char* key_str, uint8_t k32[32]) {
    const char* s = key_str ? key_str : "";
    size_t slen = strlen(s);
    uint8_t prk[32];
    const uint8_t salt[] = "mulk-aead-hkdf-salt-v2";
    const uint8_t info[] = "mulk-xchacha20-poly1305-v2";
    mulk_hmac_sha256(salt, sizeof(salt) - 1u, (const uint8_t*)s, slen, prk);
    uint8_t expand_in[sizeof(info)];
    memcpy(expand_in, info, sizeof(info) - 1u);
    expand_in[sizeof(info) - 1u] = 0x01u;
    mulk_hmac_sha256(prk, sizeof(prk), expand_in, sizeof(expand_in), k32);
    memset(prk, 0, sizeof(prk));
}

MULK_PQ_UNUSED static inline void mulk_aead_derive_key_u64(uint64_t key_u64, uint8_t k32[32]) {
    uint8_t in[24];
    memcpy(in, "mulk-key-u64-v1:", 16u);
    mulk_store_le64(in + 16, key_u64);
    mulk_sha256(in, sizeof(in), k32);
}

/* RFC 5869 HKDF-SHA256 Extract + Expand for raw Bytes keys (e.g. ML-KEM-768 sharedSecret) */
MULK_PQ_UNUSED static inline void mulk_aead_derive_key_bytes(MulkBytes key_bytes, uint8_t k32[32]) {
    if (!key_bytes.data || key_bytes.len <= 0) {
        fprintf(stderr, "panic: AEAD key Bytes must be non-empty\n");
        exit(1);
    }
    uint8_t prk[32];
    const uint8_t salt[] = "mulk-aead-hkdf-bytes-salt-v2";
    const uint8_t info[] = "mulk-xchacha20-poly1305-bytes-v2";
    mulk_hmac_sha256(salt, sizeof(salt) - 1u, key_bytes.data, (size_t)key_bytes.len, prk);
    uint8_t expand_in[sizeof(info)];
    memcpy(expand_in, info, sizeof(info) - 1u);
    expand_in[sizeof(info) - 1u] = 0x01u;
    mulk_hmac_sha256(prk, sizeof(prk), expand_in, sizeof(expand_in), k32);
    volatile uint8_t* vp = prk;
    for (size_t i = 0; i < sizeof(prk); ++i) vp[i] = 0u;
}

MULK_PQ_UNUSED static inline MulkSealed mulk_aead_seal_bytes(
    const uint8_t* pt, uint16_t len, uint8_t kind, const uint8_t k32[32]
) {
    MulkSealed out;
    memset(&out, 0, sizeof(out));
    if (len > 512u) {
        fprintf(stderr, "panic: AEAD payload length %u exceeds maximum 512 bytes\n", (unsigned)len);
        exit(1);
    }
    out.len = len;
    out.kind = kind;
    mulk_aead_next_nonce(out.nonce);
    uint8_t subkey[32], subnonce[12];
    mulk_hchacha20(k32, out.nonce, subkey);
    memset(subnonce, 0, 4u);
    memcpy(subnonce + 4u, out.nonce + 16u, 8u);
    mulk_chacha20_poly1305_seal(subkey, subnonce, (const uint8_t*)"mulk-aead-v2", 12u, pt, len, out.ct, out.tag);
    memset(subkey, 0, sizeof(subkey));
    mulk_hex_encode(out.nonce, 24u, out.hex);
    mulk_hex_encode(out.ct, len, out.hex + 48u);
    mulk_hex_encode(out.tag, 16u, out.hex + 48u + (size_t)len * 2u);
    return out;
}

MULK_PQ_UNUSED static inline void mulk_aead_open_bytes(
    MulkSealed s, const uint8_t k32[32], uint8_t* pt_out, size_t max_len
) {
    if (s.len > max_len || s.len > 512u) {
        fprintf(stderr, "panic: AEAD payload length mismatch\n");
        exit(1);
    }
    uint8_t subkey[32], subnonce[12];
    mulk_hchacha20(k32, s.nonce, subkey);
    memset(subnonce, 0, 4u);
    memcpy(subnonce + 4u, s.nonce + 16u, 8u);
    bool ok = mulk_chacha20_poly1305_open(subkey, subnonce, (const uint8_t*)"mulk-aead-v2", 12u, s.ct, s.len, s.tag, pt_out);
    memset(subkey, 0, sizeof(subkey));
    if (!ok) {
        fprintf(stderr, "panic: AEAD authentication failed\n");
        exit(1);
    }
}

MULK_PQ_UNUSED static inline MulkSealed mulk_encrypt_f64_str(double val, const char* key) {
    uint8_t k32[32], pt[8];
    mulk_aead_derive_key_str(key, k32);
    uint64_t bits = 0;
    memcpy(&bits, &val, sizeof(bits));
    mulk_store_le64(pt, bits);
    return mulk_aead_seal_bytes(pt, 8u, 0u, k32);
}

MULK_PQ_UNUSED static inline MulkSealed mulk_encrypt_f64_u64(double val, uint64_t key) {
    uint8_t k32[32], pt[8];
    mulk_aead_derive_key_u64(key, k32);
    uint64_t bits = 0;
    memcpy(&bits, &val, sizeof(bits));
    mulk_store_le64(pt, bits);
    return mulk_aead_seal_bytes(pt, 8u, 0u, k32);
}

MULK_PQ_UNUSED static inline MulkSealed mulk_encrypt_f64_bytes(double val, MulkBytes key) {
    uint8_t k32[32], pt[8];
    mulk_aead_derive_key_bytes(key, k32);
    uint64_t bits = 0;
    memcpy(&bits, &val, sizeof(bits));
    mulk_store_le64(pt, bits);
    MulkSealed s = mulk_aead_seal_bytes(pt, 8u, 0u, k32);
    volatile uint8_t* vk = k32;
    for (size_t i = 0; i < sizeof(k32); ++i) vk[i] = 0u;
    return s;
}

MULK_PQ_UNUSED static inline MulkSealed mulk_encrypt_i64_str(int64_t val, const char* key) {
    uint8_t k32[32], pt[8];
    mulk_aead_derive_key_str(key, k32);
    mulk_store_le64(pt, (uint64_t)val);
    return mulk_aead_seal_bytes(pt, 8u, 1u, k32);
}

MULK_PQ_UNUSED static inline MulkSealed mulk_encrypt_i64_u64(int64_t val, uint64_t key) {
    uint8_t k32[32], pt[8];
    mulk_aead_derive_key_u64(key, k32);
    mulk_store_le64(pt, (uint64_t)val);
    return mulk_aead_seal_bytes(pt, 8u, 1u, k32);
}

MULK_PQ_UNUSED static inline MulkSealed mulk_encrypt_i64_bytes(int64_t val, MulkBytes key) {
    uint8_t k32[32], pt[8];
    mulk_aead_derive_key_bytes(key, k32);
    mulk_store_le64(pt, (uint64_t)val);
    MulkSealed s = mulk_aead_seal_bytes(pt, 8u, 1u, k32);
    volatile uint8_t* vk = k32;
    for (size_t i = 0; i < sizeof(k32); ++i) vk[i] = 0u;
    return s;
}

MULK_PQ_UNUSED static inline MulkSealed mulk_encrypt_bool_str(bool val, const char* key) {
    uint8_t k32[32], pt[1];
    mulk_aead_derive_key_str(key, k32);
    pt[0] = val ? 1u : 0u;
    return mulk_aead_seal_bytes(pt, 1u, 3u, k32);
}

MULK_PQ_UNUSED static inline MulkSealed mulk_encrypt_bool_u64(bool val, uint64_t key) {
    uint8_t k32[32], pt[1];
    mulk_aead_derive_key_u64(key, k32);
    pt[0] = val ? 1u : 0u;
    return mulk_aead_seal_bytes(pt, 1u, 3u, k32);
}

MULK_PQ_UNUSED static inline MulkSealed mulk_encrypt_bool_bytes(bool val, MulkBytes key) {
    uint8_t k32[32], pt[1];
    mulk_aead_derive_key_bytes(key, k32);
    pt[0] = val ? 1u : 0u;
    MulkSealed s = mulk_aead_seal_bytes(pt, 1u, 3u, k32);
    volatile uint8_t* vk = k32;
    for (size_t i = 0; i < sizeof(k32); ++i) vk[i] = 0u;
    return s;
}

MULK_PQ_UNUSED static inline MulkSealed mulk_encrypt_str_str(const char* val, const char* key) {
    uint8_t k32[32];
    mulk_aead_derive_key_str(key, k32);
    const char* s = val ? val : "";
    size_t slen = strlen(s);
    if (slen > 511u) {
        fprintf(stderr, "panic: AEAD string plaintext length %zu exceeds max 511 bytes\n", slen);
        exit(1);
    }
    return mulk_aead_seal_bytes((const uint8_t*)s, (uint16_t)slen, 4u, k32);
}

MULK_PQ_UNUSED static inline MulkSealed mulk_encrypt_str_u64(const char* val, uint64_t key) {
    uint8_t k32[32];
    mulk_aead_derive_key_u64(key, k32);
    const char* s = val ? val : "";
    size_t slen = strlen(s);
    if (slen > 511u) {
        fprintf(stderr, "panic: AEAD string plaintext length %zu exceeds max 511 bytes\n", slen);
        exit(1);
    }
    return mulk_aead_seal_bytes((const uint8_t*)s, (uint16_t)slen, 4u, k32);
}

MULK_PQ_UNUSED static inline MulkSealed mulk_encrypt_str_bytes(const char* val, MulkBytes key) {
    uint8_t k32[32];
    mulk_aead_derive_key_bytes(key, k32);
    const char* s = val ? val : "";
    size_t slen = strlen(s);
    if (slen > 511u) {
        fprintf(stderr, "panic: AEAD string plaintext length %zu exceeds max 511 bytes\n", slen);
        exit(1);
    }
    MulkSealed out = mulk_aead_seal_bytes((const uint8_t*)s, (uint16_t)slen, 4u, k32);
    volatile uint8_t* vk = k32;
    for (size_t i = 0; i < sizeof(k32); ++i) vk[i] = 0u;
    return out;
}

MULK_PQ_UNUSED static inline double mulk_decrypt_f64_str(MulkSealed s, const char* key) {
    uint8_t k32[32], pt[8];
    mulk_aead_derive_key_str(key, k32);
    mulk_aead_open_bytes(s, k32, pt, sizeof(pt));
    uint64_t bits = 0;
    for (int i = 0; i < 8; ++i) bits |= ((uint64_t)pt[i]) << (i * 8);
    double out = 0.0;
    memcpy(&out, &bits, sizeof(out));
    return out;
}

MULK_PQ_UNUSED static inline double mulk_decrypt_f64_u64(MulkSealed s, uint64_t key) {
    uint8_t k32[32], pt[8];
    mulk_aead_derive_key_u64(key, k32);
    mulk_aead_open_bytes(s, k32, pt, sizeof(pt));
    uint64_t bits = 0;
    for (int i = 0; i < 8; ++i) bits |= ((uint64_t)pt[i]) << (i * 8);
    double out = 0.0;
    memcpy(&out, &bits, sizeof(out));
    return out;
}

MULK_PQ_UNUSED static inline double mulk_decrypt_f64_bytes(MulkSealed s, MulkBytes key) {
    uint8_t k32[32], pt[8];
    mulk_aead_derive_key_bytes(key, k32);
    mulk_aead_open_bytes(s, k32, pt, sizeof(pt));
    volatile uint8_t* vk = k32;
    for (size_t i = 0; i < sizeof(k32); ++i) vk[i] = 0u;
    uint64_t bits = 0;
    for (int i = 0; i < 8; ++i) bits |= ((uint64_t)pt[i]) << (i * 8);
    double out = 0.0;
    memcpy(&out, &bits, sizeof(out));
    return out;
}

MULK_PQ_UNUSED static inline int64_t mulk_decrypt_i64_str(MulkSealed s, const char* key) {
    uint8_t k32[32], pt[8];
    mulk_aead_derive_key_str(key, k32);
    mulk_aead_open_bytes(s, k32, pt, sizeof(pt));
    uint64_t v = 0;
    for (int i = 0; i < 8; ++i) v |= ((uint64_t)pt[i]) << (i * 8);
    return (int64_t)v;
}

MULK_PQ_UNUSED static inline int64_t mulk_decrypt_i64_u64(MulkSealed s, uint64_t key) {
    uint8_t k32[32], pt[8];
    mulk_aead_derive_key_u64(key, k32);
    mulk_aead_open_bytes(s, k32, pt, sizeof(pt));
    uint64_t v = 0;
    for (int i = 0; i < 8; ++i) v |= ((uint64_t)pt[i]) << (i * 8);
    return (int64_t)v;
}

MULK_PQ_UNUSED static inline int64_t mulk_decrypt_i64_bytes(MulkSealed s, MulkBytes key) {
    uint8_t k32[32], pt[8];
    mulk_aead_derive_key_bytes(key, k32);
    mulk_aead_open_bytes(s, k32, pt, sizeof(pt));
    volatile uint8_t* vk = k32;
    for (size_t i = 0; i < sizeof(k32); ++i) vk[i] = 0u;
    uint64_t v = 0;
    for (int i = 0; i < 8; ++i) v |= ((uint64_t)pt[i]) << (i * 8);
    return (int64_t)v;
}

MULK_PQ_UNUSED static inline bool mulk_decrypt_bool_str(MulkSealed s, const char* key) {
    uint8_t k32[32], pt[1];
    mulk_aead_derive_key_str(key, k32);
    mulk_aead_open_bytes(s, k32, pt, sizeof(pt));
    return pt[0] != 0u;
}

MULK_PQ_UNUSED static inline bool mulk_decrypt_bool_u64(MulkSealed s, uint64_t key) {
    uint8_t k32[32], pt[1];
    mulk_aead_derive_key_u64(key, k32);
    mulk_aead_open_bytes(s, k32, pt, sizeof(pt));
    return pt[0] != 0u;
}

MULK_PQ_UNUSED static inline bool mulk_decrypt_bool_bytes(MulkSealed s, MulkBytes key) {
    uint8_t k32[32], pt[1];
    mulk_aead_derive_key_bytes(key, k32);
    mulk_aead_open_bytes(s, k32, pt, sizeof(pt));
    volatile uint8_t* vk = k32;
    for (size_t i = 0; i < sizeof(k32); ++i) vk[i] = 0u;
    return pt[0] != 0u;
}

MULK_PQ_UNUSED static inline const char* mulk_decrypt_str_str(MulkSealed s, const char* key) {
    static char out_slots[8][513];
    static _Atomic uint32_t out_idx = 0;
    char* out = out_slots[atomic_fetch_add_explicit(&out_idx, 1u, memory_order_relaxed) & 7u];
    uint8_t k32[32], pt[512];
    mulk_aead_derive_key_str(key, k32);
    mulk_aead_open_bytes(s, k32, pt, sizeof(pt));
    memcpy(out, pt, s.len);
    out[s.len] = '\0';
    return out;
}

MULK_PQ_UNUSED static inline const char* mulk_decrypt_str_u64(MulkSealed s, uint64_t key) {
    static char out_slots[8][513];
    static _Atomic uint32_t out_idx = 0;
    char* out = out_slots[atomic_fetch_add_explicit(&out_idx, 1u, memory_order_relaxed) & 7u];
    uint8_t k32[32], pt[512];
    mulk_aead_derive_key_u64(key, k32);
    mulk_aead_open_bytes(s, k32, pt, sizeof(pt));
    memcpy(out, pt, s.len);
    out[s.len] = '\0';
    return out;
}

MULK_PQ_UNUSED static inline const char* mulk_decrypt_str_bytes(MulkSealed s, MulkBytes key) {
    static char out_slots[8][513];
    static _Atomic uint32_t out_idx = 0;
    char* out = out_slots[atomic_fetch_add_explicit(&out_idx, 1u, memory_order_relaxed) & 7u];
    uint8_t k32[32], pt[512];
    mulk_aead_derive_key_bytes(key, k32);
    mulk_aead_open_bytes(s, k32, pt, sizeof(pt));
    volatile uint8_t* vk = k32;
    for (size_t i = 0; i < sizeof(k32); ++i) vk[i] = 0u;
    memcpy(out, pt, s.len);
    out[s.len] = '\0';
    return out;
}

MULK_PQ_UNUSED static inline uint64_t mulk_sealed_tag_u64(MulkSealed s) {
    uint64_t t = 0;
    for (int i = 0; i < 8; ++i) t |= ((uint64_t)s.tag[i]) << (i * 8);
    return t;
}

MULK_PQ_UNUSED static inline const char* mulk_sealed_hex(MulkSealed s) {
    static char out_slots[8][1120];
    static _Atomic uint32_t out_idx = 0;
    char* out = out_slots[atomic_fetch_add_explicit(&out_idx, 1u, memory_order_relaxed) & 7u];
    snprintf(out, 1120u, "%s", s.hex);
    return out;
}
#endif

/* Scalar AEAD wrapper backed by full RFC 8439 ChaCha20-Poly1305 (prototype helper) */
MULK_PQ_UNUSED static inline uint64_t mulk_aead_chacha_seal(
    uint64_t plaintext, uint64_t key, uint64_t nonce
) {
    uint8_t k[32], n[12] = {0}, pt[8], ct[8], tag[16];
    mulk_aead_derive_key_u64(key, k);
    mulk_store_le64(n, nonce);
    mulk_store_le64(pt, plaintext);
    mulk_chacha20_poly1305_seal(k, n, (const uint8_t*)"mulk-pq-v1", 10u, pt, 8u, ct, tag);
    uint64_t t = 0;
    for (int i = 0; i < 8; ++i) t |= ((uint64_t)tag[i]) << (i * 8);
    return t;
}

/* Lightweight Z_3329 NTT 16-lane prototype checksum (non-cryptographic PQ demo helper) */
MULK_PQ_UNUSED static inline uint64_t mulk_mlkem_ntt_checksum(uint64_t seed_coeff) {
    uint32_t poly[16];
    for (int i = 0; i < 16; ++i) {
        poly[i] = (uint32_t)((seed_coeff + (uint64_t)i * 17ULL) % 3329ULL);
    }
    for (int len = 8; len >= 1; len >>= 1) {
        for (int start = 0; start < 16; start += 2 * len) {
            for (int j = start; j < start + len; ++j) {
                uint32_t t = (poly[j + len] * 17u) % 3329u;
                poly[j + len] = (poly[j] + 3329u - t) % 3329u;
                poly[j] = (poly[j] + t) % 3329u;
            }
        }
    }
    uint64_t acc = 0;
    for (int i = 0; i < 16; ++i) acc = (acc * 33u + poly[i]) % 3329ULL;
    return acc;
}

/* Lightweight hash-equality signature verification prototype (NOT FIPS 204 ML-DSA) */
MULK_PQ_UNUSED static inline bool mulk_mldsa_verify_sig_prototype(uint64_t pk_hash, uint64_t sig_hash) {
    uint64_t diff = pk_hash ^ sig_hash;
    return (diff == 0ULL) && (pk_hash != 0ULL);
}

#endif // MULK_PQ_AEAD_RT_H
