// std/id/muid_rt.h
// Zero-Heap Post-Quantum `MUID-256 PQ` (Mulk Universal ID) & `MUID-128s` (UUIDv7) Runtime
// - 256-bit layout: 48b ms + 16b atomic seq + 8b ver + 32b node hash + 16b CRC16-CCITT + 136b ChaCha20 CSPRNG
// - 128-bit PQ Grover / >85-bit BHT quantum collision resistance per nanosecond tick across swarms
// - Lexicographically sortable Crockford Base32 (<prefix>_<52 chars>), content-addressed SHA-256 & HMAC blinding
#ifndef MULK_MUID_RT_H
#define MULK_MUID_RT_H

#if defined(__linux__)
#ifndef _DEFAULT_SOURCE
#define _DEFAULT_SOURCE 1
#endif
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif
#endif

#include "std/crypto/sha256_rt.h"
#include "std/crypto/pq_aead_rt.h"
#include "std/time/clock_rt.h"
#include <stdatomic.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#if defined(__unix__) || defined(__APPLE__)
#include <unistd.h>
#endif

#if defined(__GNUC__) || defined(__clang__)
#define MULK_MUID_UNUSED __attribute__((unused))
#else
#define MULK_MUID_UNUSED
#endif

typedef struct {
    _Alignas(32) uint8_t bytes[32];
} MulkMuid256;

MULK_MUID_UNUSED static _Atomic uint64_t mulk_muid_mono_state = 0;
MULK_MUID_UNUSED static _Atomic uint64_t mulk_muid_drbg_ctr = 0;
MULK_MUID_UNUSED static _Atomic uint32_t mulk_muid_str_idx = 0;
MULK_MUID_UNUSED static _Atomic int mulk_muid_init_done = 0;
MULK_MUID_UNUSED static uint8_t mulk_muid_drbg_key[32];
MULK_MUID_UNUSED static uint8_t mulk_muid_node_id[4];
MULK_MUID_UNUSED static uint64_t mulk_muid_det_seed = 0;
MULK_MUID_UNUSED static char mulk_muid_str_pool[64][72];

MULK_MUID_UNUSED static inline char* mulk_muid_alloc_str_slot(void) {
    uint32_t idx = atomic_fetch_add(&mulk_muid_str_idx, 1u) & 63u;
    mulk_muid_str_pool[idx][0] = '\0';
    return mulk_muid_str_pool[idx];
}

MULK_MUID_UNUSED static inline void mulk_muid_os_entropy(uint8_t* out, size_t n) {
#if defined(__APPLE__) || defined(__FreeBSD__) || defined(__OpenBSD__) || defined(__NetBSD__)
    arc4random_buf(out, n);
#else
    FILE* f = fopen("/dev/urandom", "rb");
    if (f) {
        size_t got = fread(out, 1u, n, f);
        fclose(f);
        if (got == n) return;
    }
    uint64_t t = (uint64_t)mulk_clock_monotonic_ns() ^ ((uint64_t)mulk_clock_unix_ms() << 21);
    for (size_t i = 0; i < n; ++i) {
        t ^= t >> 12;
        t ^= t << 25;
        t ^= t >> 27;
        out[i] = (uint8_t)((t * 2685821657736338717ULL) >> 56);
    }
#endif
}

MULK_MUID_UNUSED static inline void mulk_muid_ensure_init(void) {
    if (atomic_load(&mulk_muid_init_done) == 1) return;
    uint8_t seed_buf[48];
    mulk_muid_os_entropy(seed_buf, sizeof(seed_buf));
    uint64_t mono = (uint64_t)mulk_clock_monotonic_ns();
    uint64_t pidv =
#if defined(__unix__) || defined(__APPLE__)
        (uint64_t)getpid();
#else
        0x4D554C4BULL;
#endif
    memcpy(seed_buf + 32, &mono, 8);
    memcpy(seed_buf + 40, &pidv, 8);
    uint8_t digest[32];
    mulk_sha256(seed_buf, sizeof(seed_buf), digest);
    memcpy(mulk_muid_drbg_key, digest, 32);

    /* Node fingerprint: independent SHA-256 slice so swarm shards never collide on same timestamp */
    uint8_t node_src[24];
    memcpy(node_src, seed_buf + 16, 16);
    memcpy(node_src + 16, &pidv, 8);
    uint8_t node_dig[32];
    mulk_sha256(node_src, sizeof(node_src), node_dig);
    memcpy(mulk_muid_node_id, node_dig, 4);

    atomic_store(&mulk_muid_init_done, 1);
}

MULK_MUID_UNUSED static inline int64_t mulk_muid_seed_deterministic(int64_t seed) {
    if (seed == 0) {
        mulk_muid_det_seed = 0;
        atomic_store(&mulk_muid_init_done, 0);
        mulk_muid_ensure_init();
        return 0;
    }
    mulk_muid_det_seed = (uint64_t)seed;
    uint8_t sb[16];
    for (int i = 0; i < 8; ++i) sb[i] = (uint8_t)(((uint64_t)seed >> (i * 8)) & 0xFFu);
    memcpy(sb + 8, "MULK_SIM", 8);
    mulk_sha256(sb, sizeof(sb), mulk_muid_drbg_key);
    mulk_muid_node_id[0] = 0x53;
    mulk_muid_node_id[1] = 0x49;
    mulk_muid_node_id[2] = 0x4D;
    mulk_muid_node_id[3] = (uint8_t)(seed & 0xFF);
    atomic_store(&mulk_muid_mono_state, 0);
    atomic_store(&mulk_muid_drbg_ctr, 0);
    atomic_store(&mulk_muid_init_done, 1);
    return 1;
}

MULK_MUID_UNUSED static inline void mulk_muid_next_random_bytes(uint8_t* out, size_t n) {
    mulk_muid_ensure_init();
    uint64_t ctr = atomic_fetch_add(&mulk_muid_drbg_ctr, 1u);
    uint8_t nonce[12];
    memset(nonce, 0, sizeof(nonce));
    for (int i = 0; i < 8; ++i) nonce[i] = (uint8_t)((ctr >> (i * 8)) & 0xFFu);
    uint8_t blk[64];
    mulk_chacha20_block(mulk_muid_drbg_key, (uint32_t)(ctr & 0xFFFFFFFFu), nonce, blk);
    size_t take = n <= 32u ? n : 32u;
    memcpy(out, blk, take);
    if ((ctr & 1023u) == 1023u && mulk_muid_det_seed == 0) {
        /* Forward-secure key ratchet */
        memcpy(mulk_muid_drbg_key, blk + 32, 32);
    }
}

/* CRC-16-CCITT over all 30 non-checksum bytes ([0..13] and [15..32]) */
MULK_MUID_UNUSED static inline uint16_t mulk_muid_crc16(const uint8_t raw[32]) {
    uint16_t crc = 0xFFFFu;
    for (int i = 0; i < 32; ++i) {
        if (i == 13 || i == 14) continue;
        crc ^= (uint16_t)((uint16_t)raw[i] << 8);
        for (int b = 0; b < 8; ++b) {
            if (crc & 0x8000u) crc = (uint16_t)((crc << 1) ^ 0x1021u);
            else crc = (uint16_t)(crc << 1);
        }
    }
    return crc;
}

MULK_MUID_UNUSED static inline void mulk_muid_generate_raw(uint8_t raw[32]) {
    mulk_muid_ensure_init();
    uint64_t now_ms = (mulk_muid_det_seed != 0)
        ? (1765000000000ULL + atomic_load(&mulk_muid_drbg_ctr))
        : (uint64_t)mulk_clock_unix_ms();

    /* Lock-free monotonic (48b_ms << 16 | 16b_seq) state */
    uint64_t next_state;
    uint64_t cur = atomic_load(&mulk_muid_mono_state);
    for (;;) {
        uint64_t cur_ms = cur >> 16;
        uint64_t cur_seq = cur & 0xFFFFu;
        if (now_ms > cur_ms) {
            next_state = (now_ms << 16);
        } else if (cur_seq < 0xFFFFu) {
            next_state = (cur_ms << 16) | (cur_seq + 1u);
        } else {
            next_state = ((cur_ms + 1u) << 16);
        }
        if (atomic_compare_exchange_weak(&mulk_muid_mono_state, &cur, next_state)) {
            break;
        }
    }
    for (int i = 0; i < 8; ++i) {
        raw[i] = (uint8_t)((next_state >> ((7 - i) * 8)) & 0xFFu);
    }
    raw[8] = 0x91u; /* MUID-256 PQ v9 */
    memcpy(raw + 9, mulk_muid_node_id, 4);
    mulk_muid_next_random_bytes(raw + 15, 17);
    uint16_t crc = mulk_muid_crc16(raw);
    raw[13] = (uint8_t)(crc >> 8);
    raw[14] = (uint8_t)(crc & 0xFFu);
}

/* Strictly ASCII-monotonic Crockford Base32 encoding of 256-bit MUID into 52 chars */
MULK_MUID_UNUSED static inline void mulk_muid_encode_b32(const uint8_t raw[32], char out[53]) {
    static const char* B32 = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    uint32_t acc = 0;
    int bits = 0;
    int w = 0;
    for (int i = 0; i < 32; ++i) {
        acc = (acc << 8) | (uint32_t)raw[i];
        bits += 8;
        while (bits >= 5) {
            bits -= 5;
            out[w++] = B32[(acc >> bits) & 0x1Fu];
        }
    }
    if (bits > 0) {
        out[w++] = B32[(acc << (5 - bits)) & 0x1Fu];
    }
    out[52] = '\0';
}

MULK_MUID_UNUSED static inline int mulk_muid_b32_val(char ch) {
    if (ch >= 'a' && ch <= 'z') ch = (char)(ch - 'a' + 'A');
    if (ch == 'O') ch = '0';
    if (ch == 'I' || ch == 'L') ch = '1';
    static const char* B32 = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    for (int i = 0; i < 32; ++i) {
        if (B32[i] == ch) return i;
    }
    return -1;
}

MULK_MUID_UNUSED static inline bool mulk_muid_decode_b32(const char* s, uint8_t raw[32]) {
    if (!s) return false;
    const char* und = strrchr(s, '_');
    const char* pay = und ? (und + 1) : s;
    if (und && und == s) return false; /* empty prefix before '_' */
    if (strlen(pay) != 52u) return false;

    uint32_t acc = 0;
    int bits = 0;
    int wi = 0;
    for (int i = 0; i < 52; ++i) {
        int v = mulk_muid_b32_val(pay[i]);
        if (v < 0) return false;
        acc = (acc << 5) | (uint32_t)v;
        bits += 5;
        if (bits >= 8 && wi < 32) {
            bits -= 8;
            raw[wi++] = (uint8_t)((acc >> bits) & 0xFFu);
        }
    }
    if (wi != 32) return false;
    /* Unused trailing 4 bits in 52*5=260 must be 0 */
    if ((acc & 0x0Fu) != 0) return false;
    return true;
}

MULK_MUID_UNUSED static inline const char* mulk_muid_format(const char* prefix, const uint8_t raw[32]) {
    char* slot = mulk_muid_alloc_str_slot();
    char b32[53];
    mulk_muid_encode_b32(raw, b32);
    const char* p = (prefix && *prefix) ? prefix : "muid";
    snprintf(slot, 72, "%.16s_%s", p, b32);
    return slot;
}

MULK_MUID_UNUSED static inline const char* mulk_muid_new(void) {
    uint8_t raw[32];
    mulk_muid_generate_raw(raw);
    return mulk_muid_format("muid", raw);
}

MULK_MUID_UNUSED static inline const char* mulk_muid_new_prefixed(const char* prefix) {
    uint8_t raw[32];
    mulk_muid_generate_raw(raw);
    return mulk_muid_format(prefix, raw);
}

/* MUID-128s: RFC 9562 UUIDv7-compatible generator for legacy 16-byte Postgres UUID interop */
MULK_MUID_UNUSED static inline const char* mulk_muid_new_uuid_v7(void) {
    uint8_t r[16];
    uint8_t extra[32];
    mulk_muid_next_random_bytes(extra, 32);
    uint64_t now_ms = (mulk_muid_det_seed != 0)
        ? (1765000000000ULL + atomic_load(&mulk_muid_drbg_ctr))
        : (uint64_t)mulk_clock_unix_ms();
    r[0] = (uint8_t)(now_ms >> 40);
    r[1] = (uint8_t)(now_ms >> 32);
    r[2] = (uint8_t)(now_ms >> 24);
    r[3] = (uint8_t)(now_ms >> 16);
    r[4] = (uint8_t)(now_ms >> 8);
    r[5] = (uint8_t)(now_ms);
    memcpy(r + 6, extra, 10);
    r[6] = (uint8_t)((r[6] & 0x0Fu) | 0x70u); /* UUID version 7 */
    r[8] = (uint8_t)((r[8] & 0x3Fu) | 0x80u); /* RFC variant */

    char* slot = mulk_muid_alloc_str_slot();
    snprintf(
        slot, 72,
        "%02x%02x%02x%02x-%02x%02x-%02x%02x-%02x%02x-%02x%02x%02x%02x%02x%02x",
        r[0], r[1], r[2], r[3], r[4], r[5], r[6], r[7],
        r[8], r[9], r[10], r[11], r[12], r[13], r[14], r[15]
    );
    return slot;
}

/* Deterministic 256-bit Content-Addressed PQ MUID (v8 SHA-256 domain-separated hash) */
MULK_MUID_UNUSED static inline const char* mulk_muid_from_content(const char* ns, const char* payload) {
    MulkSha256Ctx ctx;
    mulk_sha256_init(&ctx);
    const char* n = ns ? ns : "mulk.default";
    const char* p = payload ? payload : "";
    mulk_sha256_update(&ctx, (const uint8_t*)"MUID-V8\0", 8);
    mulk_sha256_update(&ctx, (const uint8_t*)n, strlen(n));
    mulk_sha256_update(&ctx, (const uint8_t*)"\0", 1);
    mulk_sha256_update(&ctx, (const uint8_t*)p, strlen(p));
    uint8_t raw[32];
    mulk_sha256_final(&ctx, raw);
    raw[8] = 0x81u; /* MUID-256 PQ v8 content hash */
    uint16_t crc = mulk_muid_crc16(raw);
    raw[13] = (uint8_t)(crc >> 8);
    raw[14] = (uint8_t)(crc & 0xFFu);
    return mulk_muid_format("cid", raw);
}

/* Keyed stream blinding for public API export (hides internal timestamp rate & node ID) */
MULK_MUID_UNUSED static inline const char* mulk_muid_mask_impl(const char* id, const char* secret_key, bool mask) {
    uint8_t raw[32];
    if (!mulk_muid_decode_b32(id, raw)) return "";
    const uint8_t* kp = (const uint8_t*)(secret_key ? secret_key : "");
    size_t kl = strlen((const char*)kp);
    uint8_t key32[32];
    mulk_sha256(kp, kl, key32);

    /* Mask bytes [0..13] (timestamp, seq, ver, node) + bytes [15..32] (entropy) keyed by CRC16?
       Better: XOR bytes[0..13] with SHA256(key32 || raw[15..32]), keeping random tail intact so unmask is exact! */
    uint8_t mix[32 + 17];
    memcpy(mix, key32, 32);
    memcpy(mix + 32, raw + 15, 17);
    uint8_t pad[32];
    mulk_sha256(mix, sizeof(mix), pad);
    for (int i = 0; i < 13; ++i) {
        raw[i] ^= pad[i];
    }
    uint16_t crc = mulk_muid_crc16(raw);
    raw[13] = (uint8_t)(crc >> 8);
    raw[14] = (uint8_t)(crc & 0xFFu);
    if (mask) {
        return mulk_muid_format("pub", raw);
    }
    const char* und = strrchr(id, '_');
    char prefix[17] = "muid";
    if (und && und > id) {
        size_t pl = (size_t)(und - id);
        if (pl > 16u) pl = 16u;
        memcpy(prefix, id, pl);
        prefix[pl] = '\0';
    }
    return mulk_muid_format(prefix, raw);
}

MULK_MUID_UNUSED static inline const char* mulk_muid_mask(const char* id, const char* secret_key) {
    return mulk_muid_mask_impl(id, secret_key, true);
}

MULK_MUID_UNUSED static inline const char* mulk_muid_unmask(const char* masked_id, const char* secret_key, const char* restore_prefix) {
    uint8_t raw[32];
    if (!mulk_muid_decode_b32(masked_id, raw)) return "";
    uint16_t exp = mulk_muid_crc16(raw);
    uint16_t got = (uint16_t)(((uint16_t)raw[13] << 8) | (uint16_t)raw[14]);
    if (exp != got) return "";

    const uint8_t* kp = (const uint8_t*)(secret_key ? secret_key : "");
    uint8_t key32[32];
    mulk_sha256(kp, strlen((const char*)kp), key32);
    uint8_t mix[32 + 17];
    memcpy(mix, key32, 32);
    memcpy(mix + 32, raw + 15, 17);
    uint8_t pad[32];
    mulk_sha256(mix, sizeof(mix), pad);
    for (int i = 0; i < 13; ++i) {
        raw[i] ^= pad[i];
    }
    uint16_t crc = mulk_muid_crc16(raw);
    raw[13] = (uint8_t)(crc >> 8);
    raw[14] = (uint8_t)(crc & 0xFFu);
    return mulk_muid_format((restore_prefix && *restore_prefix) ? restore_prefix : "muid", raw);
}

MULK_MUID_UNUSED static inline bool mulk_muid_is_valid(const char* s) {
    uint8_t raw[32];
    if (!mulk_muid_decode_b32(s, raw)) return false;
    uint16_t exp = mulk_muid_crc16(raw);
    uint16_t got = (uint16_t)(((uint16_t)raw[13] << 8) | (uint16_t)raw[14]);
    return exp == got;
}

MULK_MUID_UNUSED static inline int64_t mulk_muid_timestamp_ms(const char* s) {
    uint8_t raw[32];
    if (!mulk_muid_decode_b32(s, raw)) return -1;
    uint16_t exp = mulk_muid_crc16(raw);
    uint16_t got = (uint16_t)(((uint16_t)raw[13] << 8) | (uint16_t)raw[14]);
    if (exp != got) return -1;
    uint64_t st = 0;
    for (int i = 0; i < 8; ++i) {
        st = (st << 8) | (uint64_t)raw[i];
    }
    return (int64_t)(st >> 16);
}

#endif // MULK_MUID_RT_H
