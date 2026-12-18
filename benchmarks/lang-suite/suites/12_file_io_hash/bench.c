#if defined(__linux__)
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L /* clock_gettime, nanosleep under -std=c17 on glibc */
#endif
#endif
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#ifdef __APPLE__
#include <CommonCrypto/CommonDigest.h>
#endif

static uint64_t now_ns(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000000000ULL + (uint64_t)ts.tv_nsec;
}

#ifndef __APPLE__
static inline uint32_t rotr32(uint32_t x, uint32_t n) { return (x >> n) | (x << (32 - n)); }
static void sha256_fallback(const uint8_t* data, size_t len, uint8_t out[32]) {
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
    uint8_t* msg = (uint8_t*)calloc(padded, 1u);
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
    free(msg);
    for (int i = 0; i < 8; ++i) {
        out[i*4]=(uint8_t)(st[i]>>24);out[i*4+1]=(uint8_t)(st[i]>>16);out[i*4+2]=(uint8_t)(st[i]>>8);out[i*4+3]=(uint8_t)st[i];
    }
}
#endif

int main(void) {
    const char* chunk = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde\n";
    char* payload = (char*)malloc(32769u);
    for (int i = 0; i < 512; ++i) memcpy(payload + i * 64, chunk, 64u);
    payload[32768] = '\0';

    char* rbuf = (char*)malloc(65536u);
    const char* path = "/tmp/mulk_bench_io_c.dat";
    unlink(path);

    static const char HEX[] = "0123456789abcdef";
    uint64_t t0 = now_ns();
    int64_t acc = 0;
    for (int i = 0; i < 2800; ++i) {
        FILE* fw = fopen(path, "wb");
        if (!fw) return 1;
        size_t wn = fwrite(payload, 1u, 32768u, fw);
        fclose(fw);

        FILE* fr = fopen(path, "rb");
        if (!fr) return 1;
        size_t rn = fread(rbuf, 1u, 65535u, fr);
        fclose(fr);
        rbuf[rn] = '\0';

        uint8_t dig[32];
#ifdef __APPLE__
        CC_SHA256(rbuf, (CC_LONG)rn, dig);
#else
        sha256_fallback((const uint8_t*)rbuf, rn, dig);
#endif
        char hex[65];
        for (int b = 0; b < 32; ++b) {
            hex[b * 2] = HEX[(dig[b] >> 4) & 0xf];
            hex[b * 2 + 1] = HEX[dig[b] & 0xf];
        }
        hex[64] = '\0';
        if (wn > 0 && rn == 32768u && strlen(hex) == 64u) {
            acc += (int64_t)(rn + 64u);
        }
    }
    uint64_t dt = now_ns() - t0;
    unlink(path);
    free(payload);
    free(rbuf);
    double ops = 2800.0 * 1e9 / (double)(dt ? dt : 1);
    printf("BENCH ns=%llu val=%.1f unit=files/s sum=%lld\n", (unsigned long long)dt, ops, (long long)acc);
    return 0;
}
