#if defined(__linux__)
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L /* clock_gettime, nanosleep under -std=c17 on glibc */
#endif
#endif
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

#ifdef __APPLE__
#include <CommonCrypto/CommonDigest.h>
#include <CommonCrypto/CommonHMAC.h>
#else
#include <stdlib.h>
static inline uint32_t rotr32(uint32_t x, uint32_t n) { return (x >> n) | (x << (32 - n)); }
static void sha256_block(const uint8_t* data, size_t len, uint8_t out[32]) {
    static const uint32_t K[64] = {
        0x428a2f98u,0x71374491u,0xb5c0fbcfu,0xe9b5dba5u,0x3956c25bu,0x59f111f1u,0x923f82a4u,0xab1c5ed5u,
        0xd807aa98u,0x12835b01u,0x243185beu,0x550c7dc3u,0x72be5d74u,0x80deb1feu,0x9bdc06a7u,0xc19bf174u,
        0xe49b69c1u,0xefbe4786u,0x0fc19dc6u,0x240ca1ccu,0x2de92c6fu,0x4a7484aau,0x5cb0a9dcu,0x76f988dau,
        0x983e5152u,0xa831c66du,0xb00327c8u,0xbf597fc7u,0xc6e00bf3u,0xd5a79147u,0x06ca6351u,0x14292967u,
        0x27b70a85u,0x2e1b2138u,0x4d2c6dfcu,0x53380d13u,0x650a7354u,0x766a0abbu,0x81c2c92eu,0x92722c85u,
        0xa2bfe8a1u,0xa81a664bu,0xc24b8b70u,0xc76c51a3u,0xd192e819u,0xd6990624u,0xf40e3585u,0x106aa070u,
        0x19a4c116u,0x1e376c08u,0x2748774cu,0x34b0bcb5u,0x391c0cb3u,0x4ed8aa4au,0x5b9cca4fu,0x682e6ff3u,
        0x748f82eeu,0x78a5636fu,0x84c87814u,0x8cc70208u,0x90befffau,0xa4506cebu,0xbef9a3f7u,0xc67178f2u
    };
    uint32_t st[8] = {0x6a09e667u,0xbb67ae85u,0x3c6ef372u,0xa54ff53au,0x510e527fu,0x9b05688cu,0x1f83d9abu,0x5be0cd19u};
    size_t padded = ((len + 9u + 63u) / 64u) * 64u;
    uint8_t stack_buf[512];
    uint8_t* msg = padded <= sizeof(stack_buf) ? stack_buf : (uint8_t*)malloc(padded);
    memset(msg, 0, padded);
    memcpy(msg, data, len);
    msg[len] = 0x80u;
    uint64_t bl = (uint64_t)len * 8ULL;
    for (int i = 0; i < 8; ++i) msg[padded - 8 + i] = (uint8_t)(bl >> ((7 - i) * 8));
    for (size_t off = 0; off < padded; off += 64u) {
        uint32_t w[64];
        for (int i = 0; i < 16; ++i) {
            const uint8_t* q = msg + off + i * 4;
            w[i] = ((uint32_t)q[0]<<24)|((uint32_t)q[1]<<16)|((uint32_t)q[2]<<8)|q[3];
        }
        for (int i = 16; i < 64; ++i) {
            uint32_t s0 = rotr32(w[i-15],7)^rotr32(w[i-15],18)^(w[i-15]>>3);
            uint32_t s1 = rotr32(w[i-2],17)^rotr32(w[i-2],19)^(w[i-2]>>10);
            w[i] = w[i-16]+s0+w[i-7]+s1;
        }
        uint32_t a=st[0],b=st[1],c=st[2],d=st[3],e=st[4],f=st[5],g=st[6],h=st[7];
        for (int i = 0; i < 64; ++i) {
            uint32_t S1 = rotr32(e,6)^rotr32(e,11)^rotr32(e,25);
            uint32_t t1 = h+S1+((e&f)^((~e)&g))+K[i]+w[i];
            uint32_t S0 = rotr32(a,2)^rotr32(a,13)^rotr32(a,22);
            uint32_t t2 = S0+((a&b)^(a&c)^(b&c));
            h=g;g=f;f=e;e=d+t1;d=c;c=b;b=a;a=t1+t2;
        }
        st[0]+=a;st[1]+=b;st[2]+=c;st[3]+=d;st[4]+=e;st[5]+=f;st[6]+=g;st[7]+=h;
    }
    if (msg != stack_buf) free(msg);
    for (int i = 0; i < 8; ++i) {
        out[i*4]=(uint8_t)(st[i]>>24);out[i*4+1]=(uint8_t)(st[i]>>16);out[i*4+2]=(uint8_t)(st[i]>>8);out[i*4+3]=(uint8_t)st[i];
    }
}
static void hmac_sha256_fallback(const char* key, size_t klen, const char* msg, size_t mlen, uint8_t out[32]) {
    uint8_t kpad[64]; memset(kpad, 0x36, 64);
    for (size_t i = 0; i < klen && i < 64; ++i) kpad[i] ^= (uint8_t)key[i];
    uint8_t ibuf[64 + 512];
    memcpy(ibuf, kpad, 64); memcpy(ibuf + 64, msg, mlen);
    uint8_t ih[32]; sha256_block(ibuf, 64 + mlen, ih);
    memset(kpad, 0x5c, 64);
    for (size_t i = 0; i < klen && i < 64; ++i) kpad[i] ^= (uint8_t)key[i];
    uint8_t obuf[96]; memcpy(obuf, kpad, 64); memcpy(obuf + 64, ih, 32);
    sha256_block(obuf, 96, out);
}
#define CC_SHA256(d, l, o) sha256_block((const uint8_t*)(d), (size_t)(l), (o))
#define CCHmac(alg, k, kl, d, dl, o) hmac_sha256_fallback((const char*)(k), (kl), (const char*)(d), (dl), (o))
#define kCCHmacAlgSHA256 0
typedef size_t CC_LONG;
#endif

static uint64_t now_ns(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000000000ULL + (uint64_t)ts.tv_nsec;
}

static size_t b64url_encode(const uint8_t* in, size_t len, char* out) {
    static const char TBL[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    size_t w = 0;
    for (size_t i = 0; i < len; i += 3) {
        uint32_t b0 = in[i];
        uint32_t b1 = (i + 1 < len) ? in[i + 1] : 0;
        uint32_t b2 = (i + 2 < len) ? in[i + 2] : 0;
        uint32_t v = (b0 << 16) | (b1 << 8) | b2;
        out[w++] = TBL[(v >> 18) & 63];
        out[w++] = TBL[(v >> 12) & 63];
        if (i + 1 < len) out[w++] = TBL[(v >> 6) & 63];
        if (i + 2 < len) out[w++] = TBL[v & 63];
    }
    out[w] = '\0';
    return w;
}

static int b64url_decode_32(const char* s, size_t len, uint8_t* out) {
    uint32_t buf = 0;
    int bits = 0;
    size_t w = 0;
    for (size_t i = 0; i < len; ++i) {
        char c = s[i];
        int v = -1;
        if (c >= 'A' && c <= 'Z') v = c - 'A';
        else if (c >= 'a' && c <= 'z') v = c - 'a' + 26;
        else if (c >= '0' && c <= '9') v = c - '0' + 52;
        else if (c == '-') v = 62;
        else if (c == '_') v = 63;
        if (v < 0) continue;
        buf = (buf << 6) | (uint32_t)v;
        bits += 6;
        if (bits >= 8) {
            bits -= 8;
            if (w < 32) out[w++] = (uint8_t)((buf >> bits) & 0xFFu);
        }
    }
    return (int)w;
}

int main(void) {
    const char* hdr = "{\"alg\":\"HS256\",\"typ\":\"JWT\"}";
    const char* pay = "{\"sub\":\"u1\",\"role\":\"admin\",\"exp\":4102444800}";
    const char* key = "bench-hmac-secret-key-2026";
    size_t hlen = strlen(hdr), plen = strlen(pay), klen = strlen(key);
    const int64_t iters = 400000;
    uint64_t t0 = now_ns();
    int64_t acc = 0;

    for (int64_t i = 0; i < iters; ++i) {
        char h64[128], p64[256], sig64[64], tok[512];
        b64url_encode((const uint8_t*)hdr, hlen, h64);
        b64url_encode((const uint8_t*)pay, plen, p64);
        int slen = snprintf(tok, sizeof(tok), "%s.%s", h64, p64);
        uint8_t mac[32];
        CCHmac(kCCHmacAlgSHA256, key, klen, tok, (size_t)slen, mac);
        b64url_encode(mac, 32, sig64);
        int tlen = snprintf(tok, sizeof(tok), "%s.%s.%s", h64, p64, sig64);

        const char* dot2 = strchr(tok + strlen(h64) + 1, '.');
        uint8_t expect[32], got[32];
        CCHmac(kCCHmacAlgSHA256, key, klen, tok, (size_t)(dot2 - tok), expect);
        int ok = 0;
        if (b64url_decode_32(dot2 + 1, strlen(dot2 + 1), got) == 32) {
            uint8_t diff = 0;
            for (int k = 0; k < 32; ++k) diff |= expect[k] ^ got[k];
            ok = (diff == 0);
        }
        uint8_t dig[32];
        CC_SHA256(tok, (CC_LONG)tlen, dig);
        if (ok && (dig[0] | 1)) acc++;
    }

    uint64_t dt = now_ns() - t0;
    double ops = (double)iters * 1e9 / (double)(dt ? dt : 1);
    printf("BENCH ns=%llu val=%.1f unit=ops/s sum=%lld\n", (unsigned long long)dt, ops, (long long)acc);
    return 0;
}
