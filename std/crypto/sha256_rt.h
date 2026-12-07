// std/crypto/sha256_rt.h
// Zero-heap FIPS 180-4 SHA-256, RFC 2104 HMAC-SHA256, Base64url & constant-time compare
#ifndef MULK_SHA256_RT_H
#define MULK_SHA256_RT_H

#include <stdbool.h>
#include <stdint.h>
#include <string.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_SHA_UNUSED __attribute__((unused))
#else
#define MULK_SHA_UNUSED
#endif

MULK_SHA_UNUSED static inline uint32_t mulk_rotr32(uint32_t x, uint32_t n) {
    return (x >> n) | (x << (32u - n));
}

MULK_SHA_UNUSED static inline uint32_t mulk_load_be32(const uint8_t* p) {
    return ((uint32_t)p[0] << 24) | ((uint32_t)p[1] << 16) | ((uint32_t)p[2] << 8) | (uint32_t)p[3];
}

MULK_SHA_UNUSED static inline void mulk_store_be32(uint8_t* p, uint32_t v) {
    p[0] = (uint8_t)(v >> 24);
    p[1] = (uint8_t)(v >> 16);
    p[2] = (uint8_t)(v >> 8);
    p[3] = (uint8_t)(v);
}

typedef struct {
    uint32_t state[8];
    uint64_t total_len;
    uint8_t buf[64];
    size_t buf_len;
} MulkSha256Ctx;

MULK_SHA_UNUSED static inline void mulk_sha256_transform(MulkSha256Ctx* ctx, const uint8_t blk[64]) {
    static const uint32_t K[64] = {
        0x428a2f98u, 0x71374491u, 0xb5c0fbcfu, 0xe9b5dba5u, 0x3956c25bu, 0x59f111f1u, 0x923f82a4u, 0xab1c5ed5u,
        0xd807aa98u, 0x12835b01u, 0x243185beu, 0x550c7dc3u, 0x72be5d74u, 0x80deb1feu, 0x9bdc06a7u, 0xc19bf174u,
        0xe49b69c1u, 0xefbe4786u, 0x0fc19dc6u, 0x240ca1ccu, 0x2de92c6fu, 0x4a7484aau, 0x5cb0a9dcu, 0x76f988dau,
        0x983e5152u, 0xa831c66du, 0xb00327c8u, 0xbf597fc7u, 0xc6e00bf3u, 0xd5a79147u, 0x06ca6351u, 0x14292967u,
        0x27b70a85u, 0x2e1b2138u, 0x4d2c6dfcu, 0x53380d13u, 0x650a7354u, 0x766a0abbu, 0x81c2c92eu, 0x92722c85u,
        0xa2bfe8a1u, 0xa81a664bu, 0xc24b8b70u, 0xc76c51a3u, 0xd192e819u, 0xd6990624u, 0xf40e3585u, 0x106aa070u,
        0x19a4c116u, 0x1e376c08u, 0x2748774cu, 0x34b0bcb5u, 0x391c0cb3u, 0x4ed8aa4au, 0x5b9cca4fu, 0x682e6ff3u,
        0x748f82eeu, 0x78a5636fu, 0x84c87814u, 0x8cc70208u, 0x90befffau, 0xa4506cebu, 0xbef9a3f7u, 0xc67178f2u
    };
    uint32_t w[64];
    for (int i = 0; i < 16; ++i) w[i] = mulk_load_be32(blk + i * 4);
    for (int i = 16; i < 64; ++i) {
        uint32_t s0 = mulk_rotr32(w[i - 15], 7u) ^ mulk_rotr32(w[i - 15], 18u) ^ (w[i - 15] >> 3);
        uint32_t s1 = mulk_rotr32(w[i - 2], 17u) ^ mulk_rotr32(w[i - 2], 19u) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16] + s0 + w[i - 7] + s1;
    }
    uint32_t a = ctx->state[0], b = ctx->state[1], c = ctx->state[2], d = ctx->state[3];
    uint32_t e = ctx->state[4], f = ctx->state[5], g = ctx->state[6], h = ctx->state[7];
    for (int i = 0; i < 64; ++i) {
        uint32_t S1 = mulk_rotr32(e, 6u) ^ mulk_rotr32(e, 11u) ^ mulk_rotr32(e, 25u);
        uint32_t ch = (e & f) ^ ((~e) & g);
        uint32_t tmp1 = h + S1 + ch + K[i] + w[i];
        uint32_t S0 = mulk_rotr32(a, 2u) ^ mulk_rotr32(a, 13u) ^ mulk_rotr32(a, 22u);
        uint32_t maj = (a & b) ^ (a & c) ^ (b & c);
        uint32_t tmp2 = S0 + maj;
        h = g; g = f; f = e; e = d + tmp1;
        d = c; c = b; b = a; a = tmp1 + tmp2;
    }
    ctx->state[0] += a; ctx->state[1] += b; ctx->state[2] += c; ctx->state[3] += d;
    ctx->state[4] += e; ctx->state[5] += f; ctx->state[6] += g; ctx->state[7] += h;
}

MULK_SHA_UNUSED static inline void mulk_sha256_init(MulkSha256Ctx* ctx) {
    ctx->state[0] = 0x6a09e667u; ctx->state[1] = 0xbb67ae85u;
    ctx->state[2] = 0x3c6ef372u; ctx->state[3] = 0xa54ff53au;
    ctx->state[4] = 0x510e527fu; ctx->state[5] = 0x9b05688cu;
    ctx->state[6] = 0x1f83d9abu; ctx->state[7] = 0x5be0cd19u;
    ctx->total_len = 0;
    ctx->buf_len = 0;
}

MULK_SHA_UNUSED static inline void mulk_sha256_update(MulkSha256Ctx* ctx, const uint8_t* data, size_t len) {
    ctx->total_len += len;
    while (len > 0) {
        size_t take = 64u - ctx->buf_len;
        if (take > len) take = len;
        memcpy(ctx->buf + ctx->buf_len, data, take);
        ctx->buf_len += take;
        data += take;
        len -= take;
        if (ctx->buf_len == 64u) {
            mulk_sha256_transform(ctx, ctx->buf);
            ctx->buf_len = 0;
        }
    }
}

MULK_SHA_UNUSED static inline void mulk_sha256_final(MulkSha256Ctx* ctx, uint8_t out[32]) {
    uint64_t bit_len = ctx->total_len * 8ULL;
    ctx->buf[ctx->buf_len++] = 0x80u;
    if (ctx->buf_len > 56u) {
        memset(ctx->buf + ctx->buf_len, 0, 64u - ctx->buf_len);
        mulk_sha256_transform(ctx, ctx->buf);
        ctx->buf_len = 0;
    }
    memset(ctx->buf + ctx->buf_len, 0, 56u - ctx->buf_len);
    for (int i = 0; i < 8; ++i) {
        ctx->buf[56 + i] = (uint8_t)(bit_len >> ((7 - i) * 8));
    }
    mulk_sha256_transform(ctx, ctx->buf);
    for (int i = 0; i < 8; ++i) mulk_store_be32(out + i * 4, ctx->state[i]);
}

MULK_SHA_UNUSED static inline void mulk_sha256(const uint8_t* data, size_t len, uint8_t out[32]) {
    MulkSha256Ctx ctx;
    mulk_sha256_init(&ctx);
    if (data && len > 0) mulk_sha256_update(&ctx, data, len);
    mulk_sha256_final(&ctx, out);
}

MULK_SHA_UNUSED static inline void mulk_hmac_sha256(
    const uint8_t* key, size_t klen, const uint8_t* data, size_t dlen, uint8_t out[32]
) {
    uint8_t kblk[64];
    memset(kblk, 0, sizeof(kblk));
    if (klen > 64u) {
        mulk_sha256(key, klen, kblk);
    } else if (key && klen > 0) {
        memcpy(kblk, key, klen);
    }
    uint8_t ipad[64], opad[64];
    for (int i = 0; i < 64; ++i) {
        ipad[i] = kblk[i] ^ 0x36u;
        opad[i] = kblk[i] ^ 0x5cu;
    }
    uint8_t inner[32];
    MulkSha256Ctx ctx;
    mulk_sha256_init(&ctx);
    mulk_sha256_update(&ctx, ipad, 64u);
    if (data && dlen > 0) mulk_sha256_update(&ctx, data, dlen);
    mulk_sha256_final(&ctx, inner);

    mulk_sha256_init(&ctx);
    mulk_sha256_update(&ctx, opad, 64u);
    mulk_sha256_update(&ctx, inner, 32u);
    mulk_sha256_final(&ctx, out);
}

MULK_SHA_UNUSED static inline bool mulk_ct_memeq(const void* a, const void* b, size_t len) {
    const volatile uint8_t* pa = (const volatile uint8_t*)a;
    const volatile uint8_t* pb = (const volatile uint8_t*)b;
    uint8_t acc = 0;
    for (size_t i = 0; i < len; ++i) {
        acc |= (uint8_t)(pa[i] ^ pb[i]);
    }
    return acc == 0;
}

MULK_SHA_UNUSED static inline const char* mulk_sha256_hex(const char* input) {
    static char hex_slots[4][65];
    static size_t hex_slot_idx = 0;
    char* hex_buf = hex_slots[hex_slot_idx];
    hex_slot_idx = (hex_slot_idx + 1u) % 4u;
    static const char HEX[] = "0123456789abcdef";
    uint8_t digest[32];
    mulk_sha256((const uint8_t*)(input ? input : ""), input ? strlen(input) : 0u, digest);
    for (int i = 0; i < 32; ++i) {
        hex_buf[i * 2] = HEX[(digest[i] >> 4) & 0xf];
        hex_buf[i * 2 + 1] = HEX[digest[i] & 0xf];
    }
    hex_buf[64] = '\0';
    return hex_buf;
}

MULK_SHA_UNUSED static inline const char* mulk_hmac_sha256_hex(const char* key, const char* msg) {
    static char hex_slots[4][65];
    static size_t hex_slot_idx = 0;
    char* hex_buf = hex_slots[hex_slot_idx];
    hex_slot_idx = (hex_slot_idx + 1u) % 4u;
    static const char HEX[] = "0123456789abcdef";
    uint8_t mac[32];
    mulk_hmac_sha256(
        (const uint8_t*)(key ? key : ""), key ? strlen(key) : 0u,
        (const uint8_t*)(msg ? msg : ""), msg ? strlen(msg) : 0u,
        mac
    );
    for (int i = 0; i < 32; ++i) {
        hex_buf[i * 2] = HEX[(mac[i] >> 4) & 0xf];
        hex_buf[i * 2 + 1] = HEX[mac[i] & 0xf];
    }
    hex_buf[64] = '\0';
    return hex_buf;
}

MULK_SHA_UNUSED static inline int mulk_b64_val(unsigned char c) {
    if (c >= 'A' && c <= 'Z') return c - 'A';
    if (c >= 'a' && c <= 'z') return c - 'a' + 26;
    if (c >= '0' && c <= '9') return c - '0' + 52;
    if (c == '-' || c == '+') return 62;
    if (c == '_' || c == '/') return 63;
    return -1;
}

MULK_SHA_UNUSED static inline int64_t mulk_b64url_decode(
    const char* in, size_t in_len, uint8_t* out, size_t out_cap
) {
    uint32_t acc = 0;
    int bits = 0;
    size_t out_len = 0;
    for (size_t i = 0; i < in_len; ++i) {
        unsigned char c = (unsigned char)in[i];
        if (c == '=') break;
        int v = mulk_b64_val(c);
        if (v < 0) return -1;
        acc = (acc << 6) | (uint32_t)v;
        bits += 6;
        if (bits >= 8) {
            bits -= 8;
            if (out_len >= out_cap) return -1;
            out[out_len++] = (uint8_t)((acc >> bits) & 0xffu);
        }
    }
    return (int64_t)out_len;
}

#endif // MULK_SHA256_RT_H
