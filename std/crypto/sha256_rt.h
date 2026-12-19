// std/crypto/sha256_rt.h
// Zero-heap FIPS 180-4 SHA-256, RFC 2104 HMAC-SHA256, Base64url & constant-time compare
#ifndef MULK_SHA256_RT_H
#define MULK_SHA256_RT_H

#include <stdbool.h>
#include <stdint.h>
#include <string.h>
#if defined(__aarch64__) && !defined(__MULK_BARE_METAL__) && (defined(__linux__) || defined(__ARM_FEATURE_SHA2))
#include <arm_neon.h>
#endif
#if defined(__APPLE__) && !defined(__MULK_BARE_METAL__) && !(defined(__aarch64__) && defined(__ARM_FEATURE_SHA2))
#include <CommonCrypto/CommonDigest.h>
#include <CommonCrypto/CommonHMAC.h>
#elif !defined(__MULK_BARE_METAL__)
#include <stdatomic.h>
#if defined(__linux__) && defined(__aarch64__)
#include <sys/auxv.h>
#ifndef HWCAP_SHA2
#define HWCAP_SHA2 (1UL << 6)
#endif
#elif (defined(__linux__) || defined(__FreeBSD__)) && defined(__x86_64__)
#include <cpuid.h>
#include <immintrin.h>
#endif
#endif

#if defined(__GNUC__) || defined(__clang__)
#define MULK_SHA_UNUSED __attribute__((unused))
#else
#define MULK_SHA_UNUSED
#endif

MULK_SHA_UNUSED static inline uint32_t mulk_rotr32(uint32_t x, uint32_t n) {
    return (x >> n) | (x << (32u - n));
}

MULK_SHA_UNUSED static inline uint32_t mulk_load_be32(const uint8_t* p) {
#if defined(__GNUC__) || defined(__clang__)
    uint32_t v;
    memcpy(&v, p, sizeof(v));
#if defined(__BYTE_ORDER__) && __BYTE_ORDER__ == __ORDER_BIG_ENDIAN__
    return v;
#else
    return __builtin_bswap32(v);
#endif
#else
    return ((uint32_t)p[0] << 24) | ((uint32_t)p[1] << 16) | ((uint32_t)p[2] << 8) | (uint32_t)p[3];
#endif
}

MULK_SHA_UNUSED static inline void mulk_store_be32(uint8_t* p, uint32_t v) {
#if defined(__GNUC__) || defined(__clang__)
#if defined(__BYTE_ORDER__) && __BYTE_ORDER__ == __ORDER_BIG_ENDIAN__
    uint32_t be = v;
#else
    uint32_t be = __builtin_bswap32(v);
#endif
    memcpy(p, &be, sizeof(be));
#else
    p[0] = (uint8_t)(v >> 24);
    p[1] = (uint8_t)(v >> 16);
    p[2] = (uint8_t)(v >> 8);
    p[3] = (uint8_t)(v);
#endif
}

typedef struct {
    uint32_t state[8];
    uint64_t total_len;
    uint8_t buf[64];
    size_t buf_len;
} MulkSha256Ctx;

#if defined(__aarch64__) && !defined(__MULK_BARE_METAL__) && (defined(__linux__) || defined(__ARM_FEATURE_SHA2))
#if defined(__ARM_FEATURE_SHA2)
static inline int mulk_has_hw_sha2_arm64(void) { return 1; }
#else
MULK_SHA_UNUSED static atomic_int mulk_hw_sha2_arm64 = -1;

static inline int mulk_has_hw_sha2_arm64(void) {
    int c = atomic_load_explicit(&mulk_hw_sha2_arm64, memory_order_relaxed);
    if (c < 0) {
        c = ((getauxval(AT_HWCAP) & HWCAP_SHA2) != 0) ? 1 : 0;
        atomic_store_explicit(&mulk_hw_sha2_arm64, c, memory_order_relaxed);
    }
    return c;
}

__attribute__((target("+crypto")))
#endif
static inline void mulk_sha256_blocks_arm64(uint32_t state[8], const uint8_t* blk, size_t nblocks) {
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
    uint32x4_t s0 = vld1q_u32(state);
    uint32x4_t s1 = vld1q_u32(state + 4);
    while (nblocks-- > 0u) {
        uint32x4_t s0_orig = s0;
        uint32x4_t s1_orig = s1;
        uint32x4_t msg0 = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(blk)));
        uint32x4_t msg1 = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(blk + 16)));
        uint32x4_t msg2 = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(blk + 32)));
        uint32x4_t msg3 = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(blk + 48)));
        blk += 64u;

        for (int r = 0; r < 64; r += 16) {
            uint32x4_t t, tmp;
            t = vaddq_u32(msg0, vld1q_u32(&K[r]));
            tmp = s0; s0 = vsha256hq_u32(s0, s1, t); s1 = vsha256h2q_u32(s1, tmp, t);
            if (r < 48) msg0 = vsha256su1q_u32(vsha256su0q_u32(msg0, msg1), msg2, msg3);

            t = vaddq_u32(msg1, vld1q_u32(&K[r + 4]));
            tmp = s0; s0 = vsha256hq_u32(s0, s1, t); s1 = vsha256h2q_u32(s1, tmp, t);
            if (r < 48) msg1 = vsha256su1q_u32(vsha256su0q_u32(msg1, msg2), msg3, msg0);

            t = vaddq_u32(msg2, vld1q_u32(&K[r + 8]));
            tmp = s0; s0 = vsha256hq_u32(s0, s1, t); s1 = vsha256h2q_u32(s1, tmp, t);
            if (r < 48) msg2 = vsha256su1q_u32(vsha256su0q_u32(msg2, msg3), msg0, msg1);

            t = vaddq_u32(msg3, vld1q_u32(&K[r + 12]));
            tmp = s0; s0 = vsha256hq_u32(s0, s1, t); s1 = vsha256h2q_u32(s1, tmp, t);
            if (r < 48) msg3 = vsha256su1q_u32(vsha256su0q_u32(msg3, msg0), msg1, msg2);
        }
        s0 = vaddq_u32(s0_orig, s0);
        s1 = vaddq_u32(s1_orig, s1);
    }
    vst1q_u32(state, s0);
    vst1q_u32(state + 4, s1);
}

#if !defined(__ARM_FEATURE_SHA2)
__attribute__((target("+crypto")))
#endif
static inline void mulk_sha256_transform_arm64(uint32_t state[8], const uint8_t blk[64]) {
    mulk_sha256_blocks_arm64(state, blk, 1u);
}
#endif

#if (defined(__linux__) || defined(__FreeBSD__)) && defined(__x86_64__) && !defined(__MULK_BARE_METAL__)
MULK_SHA_UNUSED static atomic_int mulk_hw_sha2_x86 = -1;

static inline int mulk_has_hw_sha2_x86(void) {
    int c = atomic_load_explicit(&mulk_hw_sha2_x86, memory_order_relaxed);
    if (c < 0) {
        unsigned int eax = 0u, ebx = 0u, ecx = 0u, edx = 0u;
        int has_sse = __get_cpuid(1u, &eax, &ebx, &ecx, &edx) &&
                      ((ecx & (1u << 9)) != 0u) &&  /* SSSE3 */
                      ((ecx & (1u << 19)) != 0u);   /* SSE4.1 */
        unsigned int max_leaf = __get_cpuid_max(0u, NULL);
        int has_sha = (max_leaf >= 7u) &&
                      __get_cpuid_count(7u, 0u, &eax, &ebx, &ecx, &edx) &&
                      ((ebx & (1u << 29)) != 0u);   /* SHA-NI */
        c = (has_sse && has_sha) ? 1 : 0;
        atomic_store_explicit(&mulk_hw_sha2_x86, c, memory_order_relaxed);
    }
    return c;
}

__attribute__((target("sha,sse4.1,ssse3")))
static inline void mulk_sha256_transform_x86(uint32_t state[8], const uint8_t blk[64]) {
    __m128i TMP = _mm_loadu_si128((const __m128i*)&state[0]);
    __m128i STATE1 = _mm_loadu_si128((const __m128i*)&state[4]);
    TMP = _mm_shuffle_epi32(TMP, 0xB1);
    STATE1 = _mm_shuffle_epi32(STATE1, 0x1B);
    __m128i STATE0 = _mm_alignr_epi8(TMP, STATE1, 8);
    STATE1 = _mm_blend_epi16(STATE1, TMP, 0xF0);
    const __m128i ABEF_SAVE = STATE0;
    const __m128i CDGH_SAVE = STATE1;
    const __m128i MASK = _mm_set_epi64x(0x0c0d0e0f08090a0bULL, 0x0405060700010203ULL);

    __m128i MSG0 = _mm_shuffle_epi8(_mm_loadu_si128((const __m128i*)(blk)), MASK);
    __m128i MSG1 = _mm_shuffle_epi8(_mm_loadu_si128((const __m128i*)(blk + 16)), MASK);
    __m128i MSG2 = _mm_shuffle_epi8(_mm_loadu_si128((const __m128i*)(blk + 32)), MASK);
    __m128i MSG3 = _mm_shuffle_epi8(_mm_loadu_si128((const __m128i*)(blk + 48)), MASK);

#define MULK_SHA_RND(msg, k0, k1, k2, k3) do { \
    __m128i M = _mm_add_epi32((msg), _mm_set_epi32((k3), (k2), (k1), (k0))); \
    STATE1 = _mm_sha256rnds2_epu32(STATE1, STATE0, M); \
    M = _mm_shuffle_epi32(M, 0x0E); \
    STATE0 = _mm_sha256rnds2_epu32(STATE0, STATE1, M); \
} while (0)

    MULK_SHA_RND(MSG0, 0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5);
    MULK_SHA_RND(MSG1, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5);
    MULK_SHA_RND(MSG2, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3);
    MULK_SHA_RND(MSG3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174);

    MSG0 = _mm_sha256msg2_epu32(_mm_add_epi32(_mm_sha256msg1_epu32(MSG0, MSG1), _mm_alignr_epi8(MSG3, MSG2, 4)), MSG3);
    MULK_SHA_RND(MSG0, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc);
    MSG1 = _mm_sha256msg2_epu32(_mm_add_epi32(_mm_sha256msg1_epu32(MSG1, MSG2), _mm_alignr_epi8(MSG0, MSG3, 4)), MSG0);
    MULK_SHA_RND(MSG1, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da);
    MSG2 = _mm_sha256msg2_epu32(_mm_add_epi32(_mm_sha256msg1_epu32(MSG2, MSG3), _mm_alignr_epi8(MSG1, MSG0, 4)), MSG1);
    MULK_SHA_RND(MSG2, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7);
    MSG3 = _mm_sha256msg2_epu32(_mm_add_epi32(_mm_sha256msg1_epu32(MSG3, MSG0), _mm_alignr_epi8(MSG2, MSG1, 4)), MSG2);
    MULK_SHA_RND(MSG3, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967);

    MSG0 = _mm_sha256msg2_epu32(_mm_add_epi32(_mm_sha256msg1_epu32(MSG0, MSG1), _mm_alignr_epi8(MSG3, MSG2, 4)), MSG3);
    MULK_SHA_RND(MSG0, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13);
    MSG1 = _mm_sha256msg2_epu32(_mm_add_epi32(_mm_sha256msg1_epu32(MSG1, MSG2), _mm_alignr_epi8(MSG0, MSG3, 4)), MSG0);
    MULK_SHA_RND(MSG1, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85);
    MSG2 = _mm_sha256msg2_epu32(_mm_add_epi32(_mm_sha256msg1_epu32(MSG2, MSG3), _mm_alignr_epi8(MSG1, MSG0, 4)), MSG1);
    MULK_SHA_RND(MSG2, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3);
    MSG3 = _mm_sha256msg2_epu32(_mm_add_epi32(_mm_sha256msg1_epu32(MSG3, MSG0), _mm_alignr_epi8(MSG2, MSG1, 4)), MSG2);
    MULK_SHA_RND(MSG3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070);

    MSG0 = _mm_sha256msg2_epu32(_mm_add_epi32(_mm_sha256msg1_epu32(MSG0, MSG1), _mm_alignr_epi8(MSG3, MSG2, 4)), MSG3);
    MULK_SHA_RND(MSG0, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5);
    MSG1 = _mm_sha256msg2_epu32(_mm_add_epi32(_mm_sha256msg1_epu32(MSG1, MSG2), _mm_alignr_epi8(MSG0, MSG3, 4)), MSG0);
    MULK_SHA_RND(MSG1, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3);
    MSG2 = _mm_sha256msg2_epu32(_mm_add_epi32(_mm_sha256msg1_epu32(MSG2, MSG3), _mm_alignr_epi8(MSG1, MSG0, 4)), MSG1);
    MULK_SHA_RND(MSG2, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208);
    MSG3 = _mm_sha256msg2_epu32(_mm_add_epi32(_mm_sha256msg1_epu32(MSG3, MSG0), _mm_alignr_epi8(MSG2, MSG1, 4)), MSG2);
    MULK_SHA_RND(MSG3, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2);
#undef MULK_SHA_RND

    STATE0 = _mm_add_epi32(STATE0, ABEF_SAVE);
    STATE1 = _mm_add_epi32(STATE1, CDGH_SAVE);
    TMP = _mm_shuffle_epi32(STATE0, 0x1B);
    STATE1 = _mm_shuffle_epi32(STATE1, 0xB1);
    STATE0 = _mm_blend_epi16(TMP, STATE1, 0xF0);
    STATE1 = _mm_alignr_epi8(STATE1, TMP, 8);
    _mm_storeu_si128((__m128i*)&state[0], STATE0);
    _mm_storeu_si128((__m128i*)&state[4], STATE1);
}
#endif

MULK_SHA_UNUSED static inline void mulk_sha256_transform(MulkSha256Ctx* ctx, const uint8_t blk[64]) {
#if defined(__aarch64__) && !defined(__MULK_BARE_METAL__) && (defined(__linux__) || defined(__ARM_FEATURE_SHA2))
    if (mulk_has_hw_sha2_arm64()) {
        mulk_sha256_transform_arm64(ctx->state, blk);
        return;
    }
#elif (defined(__linux__) || defined(__FreeBSD__)) && defined(__x86_64__) && !defined(__MULK_BARE_METAL__)
    if (mulk_has_hw_sha2_x86()) {
        mulk_sha256_transform_x86(ctx->state, blk);
        return;
    }
#endif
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
    if (ctx->buf_len > 0u && len > 0u) {
        size_t take = 64u - ctx->buf_len;
        if (take > len) take = len;
        memcpy(ctx->buf + ctx->buf_len, data, take);
        ctx->buf_len += take;
        data += take;
        len -= take;
        if (ctx->buf_len == 64u) {
            mulk_sha256_transform(ctx, ctx->buf);
            ctx->buf_len = 0u;
        }
    }
    if (len >= 64u) {
#if defined(__aarch64__) && !defined(__MULK_BARE_METAL__) && (defined(__linux__) || defined(__ARM_FEATURE_SHA2))
        if (mulk_has_hw_sha2_arm64()) {
            size_t nblocks = len >> 6u;
            mulk_sha256_blocks_arm64(ctx->state, data, nblocks);
            data += nblocks * 64u;
            len &= 63u;
        }
#endif
        while (len >= 64u) {
            mulk_sha256_transform(ctx, data);
            data += 64u;
            len -= 64u;
        }
    }
    if (len > 0u) {
        memcpy(ctx->buf, data, len);
        ctx->buf_len = len;
    }
}

MULK_SHA_UNUSED static inline void mulk_sha256_final(MulkSha256Ctx* ctx, uint8_t out[32]) {
    uint64_t bit_len = ctx->total_len * 8ULL;
    ctx->buf[ctx->buf_len++] = 0x80u;
    if (ctx->buf_len > 56u) {
        memset(ctx->buf + ctx->buf_len, 0, 64u - ctx->buf_len);
        mulk_sha256_transform(ctx, ctx->buf);
        ctx->buf_len = 0u;
    }
    memset(ctx->buf + ctx->buf_len, 0, 56u - ctx->buf_len);
    mulk_store_be32(ctx->buf + 56u, (uint32_t)(bit_len >> 32));
    mulk_store_be32(ctx->buf + 60u, (uint32_t)bit_len);
    mulk_sha256_transform(ctx, ctx->buf);
    for (int i = 0; i < 8; ++i) mulk_store_be32(out + i * 4, ctx->state[i]);
}

MULK_SHA_UNUSED static inline void mulk_sha256(const uint8_t* data, size_t len, uint8_t out[32]) {
#if defined(__APPLE__) && !defined(__MULK_BARE_METAL__) && !(defined(__aarch64__) && defined(__ARM_FEATURE_SHA2))
    CC_SHA256(data ? data : (const uint8_t*)"", (CC_LONG)len, out);
#else
    MulkSha256Ctx ctx;
    mulk_sha256_init(&ctx);
    if (data && len > 0) mulk_sha256_update(&ctx, data, len);
    mulk_sha256_final(&ctx, out);
#endif
}

MULK_SHA_UNUSED static inline void mulk_hmac_sha256(
    const uint8_t* key, size_t klen, const uint8_t* data, size_t dlen, uint8_t out[32]
) {
#if defined(__APPLE__) && !defined(__MULK_BARE_METAL__) && !(defined(__aarch64__) && defined(__ARM_FEATURE_SHA2))
    CCHmac(kCCHmacAlgSHA256, key ? key : (const uint8_t*)"", klen, data ? data : (const uint8_t*)"", dlen, out);
#else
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
#endif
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

typedef struct {
    size_t idx;
    char slots[32][65];
} MulkShaHexTls;

MULK_SHA_UNUSED static _Thread_local MulkShaHexTls mulk_sha_hex_tls = {0u, {{0}}};

MULK_SHA_UNUSED static inline void mulk_digest_to_hex(const uint8_t digest[32], char out[65]) {
    static const char HEX[] = "0123456789abcdef";
    for (int i = 0; i < 32; ++i) {
        uint8_t b = digest[i];
        out[i * 2] = HEX[b >> 4];
        out[i * 2 + 1] = HEX[b & 0xfu];
    }
    out[64] = '\0';
}

MULK_SHA_UNUSED static inline const char* mulk_sha256_hex(const char* input) {
    MulkShaHexTls* tls = &mulk_sha_hex_tls;
    char* hex_buf = tls->slots[tls->idx];
    tls->idx = (tls->idx + 1u) & 31u;
    uint8_t digest[32];
    mulk_sha256((const uint8_t*)(input ? input : ""), input ? strlen(input) : 0u, digest);
    mulk_digest_to_hex(digest, hex_buf);
    return hex_buf;
}

MULK_SHA_UNUSED static inline const char* mulk_hmac_sha256_hex(const char* key, const char* msg) {
    MulkShaHexTls* tls = &mulk_sha_hex_tls;
    char* hex_buf = tls->slots[tls->idx];
    tls->idx = (tls->idx + 1u) & 31u;
    uint8_t mac[32];
    mulk_hmac_sha256(
        (const uint8_t*)(key ? key : ""), key ? strlen(key) : 0u,
        (const uint8_t*)(msg ? msg : ""), msg ? strlen(msg) : 0u,
        mac
    );
    mulk_digest_to_hex(mac, hex_buf);
    return hex_buf;
}

MULK_SHA_UNUSED static inline int mulk_b64_val(unsigned char c) {
    static const int8_t LUT[256] = {
        -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
        -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
        -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,62,-1,62,-1,63,
        52,53,54,55,56,57,58,59,60,61,-1,-1,-1,-1,-1,-1,
        -1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9,10,11,12,13,14,
        15,16,17,18,19,20,21,22,23,24,25,-1,-1,-1,-1,63,
        -1,26,27,28,29,30,31,32,33,34,35,36,37,38,39,40,
        41,42,43,44,45,46,47,48,49,50,51,-1,-1,-1,-1,-1,
        -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
        -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
        -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
        -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
        -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
        -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
        -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
        -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1
    };
    return (int)LUT[c];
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
