#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

#ifdef __APPLE__
#include <CommonCrypto/CommonDigest.h>
#include <CommonCrypto/CommonHMAC.h>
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
    const int64_t iters = 10000;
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
