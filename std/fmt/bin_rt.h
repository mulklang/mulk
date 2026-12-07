// std/fmt/bin_rt.h
// Zero-Heap Binary Wire & Zero-Copy Formats:
// MessagePack, RFC 8949 CBOR, Protocol Buffers Wire Format, and Zero-Copy Offset Frames
#ifndef MULK_FMT_BIN_RT_H
#define MULK_FMT_BIN_RT_H

#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_FMB_UNUSED __attribute__((unused))
#else
#define MULK_FMB_UNUSED
#endif

enum {
    MULK_FMB_SLOTS = 24,
    MULK_FMB_BUF = 4096
};

MULK_FMB_UNUSED static char mulk_fmb_slots[MULK_FMB_SLOTS][MULK_FMB_BUF];
MULK_FMB_UNUSED static size_t mulk_fmb_slot_idx = 0;

static inline char* mulk_fmb_next_slot(void) {
    size_t idx = __atomic_fetch_add(&mulk_fmb_slot_idx, 1u, __ATOMIC_RELAXED) % MULK_FMB_SLOTS;
    char* s = mulk_fmb_slots[idx];
    s[0] = '\0';
    return s;
}

static inline void mulk_fmb_to_hex(const uint8_t* in, size_t n, char* out, size_t cap) {
    static const char HEX[] = "0123456789abcdef";
    size_t w = 0;
    for (size_t i = 0; i < n && w + 2u < cap; ++i) {
        out[w++] = HEX[(in[i] >> 4) & 0x0Fu];
        out[w++] = HEX[in[i] & 0x0Fu];
    }
    out[w] = '\0';
}

static inline int mulk_fmb_hex_nibble(char c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return 10 + (c - 'a');
    if (c >= 'A' && c <= 'F') return 10 + (c - 'A');
    return -1;
}

static inline int mulk_fmb_from_hex(const char* hex, uint8_t* out, size_t cap, size_t* out_len) {
    if (!hex) return 0;
    size_t hlen = strlen(hex);
    if ((hlen & 1u) != 0u) return 0;
    size_t n = hlen >> 1u;
    if (n > cap) return 0;
    for (size_t i = 0; i < n; ++i) {
        int hi = mulk_fmb_hex_nibble(hex[i * 2u]);
        int lo = mulk_fmb_hex_nibble(hex[i * 2u + 1u]);
        if (hi < 0 || lo < 0) return 0;
        out[i] = (uint8_t)((hi << 4) | lo);
    }
    *out_len = n;
    return 1;
}

/* ============================================================================
 * 1. MessagePack Zero-Heap Binary Encoder / Decoder
 * ============================================================================ */

static inline size_t mulk_mp_write_str(uint8_t* out, size_t cap, const char* s) {
    const char* p = s ? s : "";
    size_t slen = strlen(p);
    size_t need = (slen <= 31u) ? (1u + slen) : (slen <= 255u ? 2u + slen : 3u + slen);
    if (need > cap) return 0u;
    size_t w = 0u;
    if (slen <= 31u) {
        out[w++] = (uint8_t)(0xA0u | slen);
    } else if (slen <= 255u) {
        out[w++] = 0xD9u;
        out[w++] = (uint8_t)slen;
    } else {
        out[w++] = 0xDAu;
        out[w++] = (uint8_t)((slen >> 8) & 0xFFu);
        out[w++] = (uint8_t)(slen & 0xFFu);
    }
    if (slen > 0u) { memcpy(out + w, p, slen); w += slen; }
    return w;
}

static inline size_t mulk_mp_write_i64(uint8_t* out, size_t cap, int64_t v) {
    if (v >= 0 && v <= 127 && cap >= 1u) {
        out[0] = (uint8_t)v;
        return 1u;
    }
    if (v < 0 && v >= -32 && cap >= 1u) {
        out[0] = (uint8_t)(int8_t)v;
        return 1u;
    }
    if (cap < 9u) return 0u;
    out[0] = 0xD3u; /* int64 big-endian */
    uint64_t uv = (uint64_t)v;
    for (int i = 0; i < 8; ++i) out[1 + i] = (uint8_t)((uv >> (56 - i * 8)) & 0xFFu);
    return 9u;
}

static inline size_t mulk_mp_read_str(const uint8_t* p, size_t rem, char* out, size_t ocap) {
    if (rem == 0u) return 0u;
    uint8_t b = p[0];
    size_t hdr = 0u, slen = 0u;
    if ((b & 0xE0u) == 0xA0u) { hdr = 1u; slen = b & 0x1Fu; }
    else if (b == 0xD9u && rem >= 2u) { hdr = 2u; slen = p[1]; }
    else if (b == 0xDAu && rem >= 3u) { hdr = 3u; slen = ((size_t)p[1] << 8) | p[2]; }
    else return 0u;
    if (hdr + slen > rem) return 0u;
    size_t cp = slen < ocap - 1u ? slen : ocap - 1u;
    if (cp > 0u) memcpy(out, p + hdr, cp);
    out[cp] = '\0';
    return hdr + slen;
}

static inline size_t mulk_mp_read_i64(const uint8_t* p, size_t rem, int64_t* out_v) {
    if (rem == 0u) return 0u;
    uint8_t b = p[0];
    if (b <= 0x7Fu) { *out_v = (int64_t)b; return 1u; }
    if (b >= 0xE0u) { *out_v = (int64_t)(int8_t)b; return 1u; }
    if (b == 0xCCu && rem >= 2u) { *out_v = (int64_t)p[1]; return 2u; }
    if (b == 0xD1u && rem >= 3u) { *out_v = (int64_t)(int16_t)(((uint16_t)p[1] << 8) | p[2]); return 3u; }
    if (b == 0xD2u && rem >= 5u) {
        uint32_t u = ((uint32_t)p[1] << 24) | ((uint32_t)p[2] << 16) | ((uint32_t)p[3] << 8) | p[4];
        *out_v = (int64_t)(int32_t)u;
        return 5u;
    }
    if (b == 0xD3u && rem >= 9u) {
        uint64_t u = 0;
        for (int i = 0; i < 8; ++i) u = (u << 8) | p[1 + i];
        *out_v = (int64_t)u;
        return 9u;
    }
    return 0u;
}

MULK_FMB_UNUSED static inline const char* mulk_mpack_encode_map2_hex(
    const char* k1, const char* v1, const char* k2, int64_t v2
) {
    char* out = mulk_fmb_next_slot();
    uint8_t raw[1800];
    size_t w = 0u;
    raw[w++] = 0x82u; /* fixmap(2) */
    w += mulk_mp_write_str(raw + w, sizeof(raw) - w, k1);
    w += mulk_mp_write_str(raw + w, sizeof(raw) - w, v1);
    w += mulk_mp_write_str(raw + w, sizeof(raw) - w, k2);
    w += mulk_mp_write_i64(raw + w, sizeof(raw) - w, v2);
    mulk_fmb_to_hex(raw, w, out, MULK_FMB_BUF);
    return out;
}

MULK_FMB_UNUSED static inline const char* mulk_mpack_get_str_hex(const char* hex, const char* key) {
    char* out = mulk_fmb_next_slot();
    uint8_t raw[1800];
    size_t n = 0u;
    if (!key || !mulk_fmb_from_hex(hex, raw, sizeof(raw), &n) || n < 1u) return out;
    if ((raw[0] & 0xF0u) != 0x80u) return out;
    int pairs = raw[0] & 0x0Fu;
    size_t pos = 1u;
    for (int i = 0; i < pairs && pos < n; ++i) {
        char kbuf[256];
        size_t kn = mulk_mp_read_str(raw + pos, n - pos, kbuf, sizeof(kbuf));
        if (kn == 0u) break;
        pos += kn;
        char vbuf[1024];
        size_t vn = mulk_mp_read_str(raw + pos, n - pos, vbuf, sizeof(vbuf));
        if (vn > 0u) {
            if (strcmp(kbuf, key) == 0) { snprintf(out, MULK_FMB_BUF, "%s", vbuf); return out; }
            pos += vn;
        } else {
            int64_t iv = 0;
            size_t in = mulk_mp_read_i64(raw + pos, n - pos, &iv);
            if (in == 0u) break;
            if (strcmp(kbuf, key) == 0) { snprintf(out, MULK_FMB_BUF, "%lld", (long long)iv); return out; }
            pos += in;
        }
    }
    return out;
}

MULK_FMB_UNUSED static inline int64_t mulk_mpack_get_i64_hex(const char* hex, const char* key, int64_t def_val) {
    uint8_t raw[1800];
    size_t n = 0u;
    if (!key || !mulk_fmb_from_hex(hex, raw, sizeof(raw), &n) || n < 1u) return def_val;
    if ((raw[0] & 0xF0u) != 0x80u) return def_val;
    int pairs = raw[0] & 0x0Fu;
    size_t pos = 1u;
    for (int i = 0; i < pairs && pos < n; ++i) {
        char kbuf[256];
        size_t kn = mulk_mp_read_str(raw + pos, n - pos, kbuf, sizeof(kbuf));
        if (kn == 0u) break;
        pos += kn;
        int64_t iv = 0;
        size_t in = mulk_mp_read_i64(raw + pos, n - pos, &iv);
        if (in > 0u) {
            if (strcmp(kbuf, key) == 0) return iv;
            pos += in;
        } else {
            char vbuf[256];
            size_t vn = mulk_mp_read_str(raw + pos, n - pos, vbuf, sizeof(vbuf));
            if (vn == 0u) break;
            pos += vn;
        }
    }
    return def_val;
}

/* ============================================================================
 * 2. RFC 8949 CBOR Canonical Binary Encoder / Decoder
 * ============================================================================ */

static inline size_t mulk_cbor_write_head(uint8_t major, uint64_t val, uint8_t* out, size_t cap) {
    uint8_t m = (uint8_t)((major & 0x07u) << 5);
    if (val <= 23ull && cap >= 1u) { out[0] = (uint8_t)(m | val); return 1u; }
    if (val <= 0xFFull && cap >= 2u) { out[0] = (uint8_t)(m | 24u); out[1] = (uint8_t)val; return 2u; }
    if (val <= 0xFFFFull && cap >= 3u) {
        out[0] = (uint8_t)(m | 25u);
        out[1] = (uint8_t)(val >> 8); out[2] = (uint8_t)val;
        return 3u;
    }
    if (cap >= 9u) {
        out[0] = (uint8_t)(m | 27u);
        for (int i = 0; i < 8; ++i) out[1 + i] = (uint8_t)((val >> (56 - i * 8)) & 0xFFu);
        return 9u;
    }
    return 0u;
}

static inline size_t mulk_cbor_read_head(const uint8_t* p, size_t rem, uint8_t* out_major, uint64_t* out_val) {
    if (rem == 0u) return 0u;
    *out_major = (uint8_t)(p[0] >> 5);
    uint8_t ai = (uint8_t)(p[0] & 0x1Fu);
    if (ai <= 23u) { *out_val = ai; return 1u; }
    if (ai == 24u && rem >= 2u) { *out_val = p[1]; return 2u; }
    if (ai == 25u && rem >= 3u) { *out_val = ((uint64_t)p[1] << 8) | p[2]; return 3u; }
    if (ai == 26u && rem >= 5u) {
        *out_val = ((uint64_t)p[1] << 24) | ((uint64_t)p[2] << 16) | ((uint64_t)p[3] << 8) | p[4];
        return 5u;
    }
    if (ai == 27u && rem >= 9u) {
        uint64_t v = 0;
        for (int i = 0; i < 8; ++i) v = (v << 8) | p[1 + i];
        *out_val = v;
        return 9u;
    }
    return 0u;
}

static inline size_t mulk_cbor_write_text(uint8_t* out, size_t cap, const char* s) {
    const char* p = s ? s : "";
    size_t slen = strlen(p);
    size_t h = mulk_cbor_write_head(3u, (uint64_t)slen, out, cap);
    if (h == 0u || h + slen > cap) return 0u;
    if (slen > 0u) memcpy(out + h, p, slen);
    return h + slen;
}

MULK_FMB_UNUSED static inline const char* mulk_cbor_encode_map2_hex(
    const char* k1, const char* v1, const char* k2, int64_t v2
) {
    char* out = mulk_fmb_next_slot();
    uint8_t raw[1800];
    size_t w = mulk_cbor_write_head(5u, 2ull, raw, sizeof(raw));
    w += mulk_cbor_write_text(raw + w, sizeof(raw) - w, k1);
    w += mulk_cbor_write_text(raw + w, sizeof(raw) - w, v1);
    w += mulk_cbor_write_text(raw + w, sizeof(raw) - w, k2);
    if (v2 >= 0) w += mulk_cbor_write_head(0u, (uint64_t)v2, raw + w, sizeof(raw) - w);
    else w += mulk_cbor_write_head(1u, (uint64_t)(-1 - v2), raw + w, sizeof(raw) - w);
    mulk_fmb_to_hex(raw, w, out, MULK_FMB_BUF);
    return out;
}

MULK_FMB_UNUSED static inline const char* mulk_cbor_get_str_hex(const char* hex, const char* key) {
    char* out = mulk_fmb_next_slot();
    uint8_t raw[1800];
    size_t n = 0u;
    if (!key || !mulk_fmb_from_hex(hex, raw, sizeof(raw), &n)) return out;
    uint8_t mj = 0; uint64_t mlen = 0;
    size_t pos = mulk_cbor_read_head(raw, n, &mj, &mlen);
    if (pos == 0u || mj != 5u) return out;
    for (uint64_t i = 0; i < mlen && pos < n; ++i) {
        uint8_t km = 0; uint64_t klen = 0;
        size_t kh = mulk_cbor_read_head(raw + pos, n - pos, &km, &klen);
        if (kh == 0u || km != 3u || pos + kh + klen > n) break;
        char kbuf[256];
        size_t cp = klen < sizeof(kbuf) - 1u ? (size_t)klen : sizeof(kbuf) - 1u;
        memcpy(kbuf, raw + pos + kh, cp);
        kbuf[cp] = '\0';
        pos += kh + (size_t)klen;

        uint8_t vm = 0; uint64_t vval = 0;
        size_t vh = mulk_cbor_read_head(raw + pos, n - pos, &vm, &vval);
        if (vh == 0u) break;
        pos += vh;
        if (vm == 3u) {
            if (pos + vval > n) break;
            if (strcmp(kbuf, key) == 0) {
                size_t vc = vval < MULK_FMB_BUF - 1u ? (size_t)vval : MULK_FMB_BUF - 1u;
                memcpy(out, raw + pos, vc);
                out[vc] = '\0';
                return out;
            }
            pos += (size_t)vval;
        } else if (vm == 0u || vm == 1u) {
            int64_t iv = (vm == 0u) ? (int64_t)vval : (-1 - (int64_t)vval);
            if (strcmp(kbuf, key) == 0) {
                snprintf(out, MULK_FMB_BUF, "%lld", (long long)iv);
                return out;
            }
        } else {
            break;
        }
    }
    return out;
}

MULK_FMB_UNUSED static inline int64_t mulk_cbor_get_i64_hex(const char* hex, const char* key, int64_t def_val) {
    const char* s = mulk_cbor_get_str_hex(hex, key);
    if (!s[0]) return def_val;
    return strtoll(s, NULL, 10);
}

/* ============================================================================
 * 3. Protocol Buffers (protobuf) Base-128 Varint & Wire Codec
 * ============================================================================ */

static inline size_t mulk_pb_varint_enc(uint64_t v, uint8_t* out, size_t cap) {
    size_t w = 0u;
    while (w < cap) {
        uint8_t b = (uint8_t)(v & 0x7Fu);
        v >>= 7u;
        if (v != 0ull) b |= 0x80u;
        out[w++] = b;
        if (v == 0ull) return w;
    }
    return 0u;
}

static inline size_t mulk_pb_varint_dec(const uint8_t* p, size_t rem, uint64_t* out_v) {
    uint64_t v = 0ull;
    int shift = 0;
    for (size_t i = 0u; i < rem && i < 10u; ++i) {
        v |= (uint64_t)(p[i] & 0x7Fu) << shift;
        if ((p[i] & 0x80u) == 0u) { *out_v = v; return i + 1u; }
        shift += 7;
    }
    return 0u;
}

/* Encode 3-field protobuf message: field 1 = str, field 2 = varint i64, field 3 = str */
MULK_FMB_UNUSED static inline const char* mulk_pb_encode_msg3_hex(
    const char* f1_str, int64_t f2_int, const char* f3_str
) {
    char* out = mulk_fmb_next_slot();
    uint8_t raw[1800];
    size_t w = 0u;
    const char* s1 = f1_str ? f1_str : "";
    const char* s3 = f3_str ? f3_str : "";
    size_t l1 = strlen(s1), l3 = strlen(s3);

    w += mulk_pb_varint_enc((1ull << 3) | 2ull, raw + w, sizeof(raw) - w); /* tag 1, len */
    w += mulk_pb_varint_enc((uint64_t)l1, raw + w, sizeof(raw) - w);
    if (l1 > 0u && w + l1 <= sizeof(raw)) { memcpy(raw + w, s1, l1); w += l1; }

    w += mulk_pb_varint_enc((2ull << 3) | 0ull, raw + w, sizeof(raw) - w); /* tag 2, varint */
    uint64_t zz = ((uint64_t)f2_int << 1) ^ (uint64_t)(f2_int >> 63);
    w += mulk_pb_varint_enc(zz, raw + w, sizeof(raw) - w);

    w += mulk_pb_varint_enc((3ull << 3) | 2ull, raw + w, sizeof(raw) - w); /* tag 3, len */
    w += mulk_pb_varint_enc((uint64_t)l3, raw + w, sizeof(raw) - w);
    if (l3 > 0u && w + l3 <= sizeof(raw)) { memcpy(raw + w, s3, l3); w += l3; }

    mulk_fmb_to_hex(raw, w, out, MULK_FMB_BUF);
    return out;
}

MULK_FMB_UNUSED static inline const char* mulk_pb_read_str_hex(const char* hex, int64_t target_field) {
    char* out = mulk_fmb_next_slot();
    uint8_t raw[1800];
    size_t n = 0u, pos = 0u;
    if (!mulk_fmb_from_hex(hex, raw, sizeof(raw), &n)) return out;
    while (pos < n) {
        uint64_t tag = 0ull;
        size_t tn = mulk_pb_varint_dec(raw + pos, n - pos, &tag);
        if (tn == 0u) break;
        pos += tn;
        int64_t fnum = (int64_t)(tag >> 3);
        uint8_t wt = (uint8_t)(tag & 7u);
        if (wt == 0u) {
            uint64_t val = 0ull;
            size_t vn = mulk_pb_varint_dec(raw + pos, n - pos, &val);
            if (vn == 0u) break;
            pos += vn;
        } else if (wt == 2u) {
            uint64_t slen = 0ull;
            size_t ln = mulk_pb_varint_dec(raw + pos, n - pos, &slen);
            if (ln == 0u || pos + ln + slen > n) break;
            pos += ln;
            if (fnum == target_field) {
                size_t cp = slen < MULK_FMB_BUF - 1u ? (size_t)slen : MULK_FMB_BUF - 1u;
                memcpy(out, raw + pos, cp);
                out[cp] = '\0';
                return out;
            }
            pos += (size_t)slen;
        } else {
            break;
        }
    }
    return out;
}

MULK_FMB_UNUSED static inline int64_t mulk_pb_read_i64_hex(const char* hex, int64_t target_field, int64_t def_val) {
    uint8_t raw[1800];
    size_t n = 0u, pos = 0u;
    if (!mulk_fmb_from_hex(hex, raw, sizeof(raw), &n)) return def_val;
    while (pos < n) {
        uint64_t tag = 0ull;
        size_t tn = mulk_pb_varint_dec(raw + pos, n - pos, &tag);
        if (tn == 0u) break;
        pos += tn;
        int64_t fnum = (int64_t)(tag >> 3);
        uint8_t wt = (uint8_t)(tag & 7u);
        if (wt == 0u) {
            uint64_t zz = 0ull;
            size_t vn = mulk_pb_varint_dec(raw + pos, n - pos, &zz);
            if (vn == 0u) break;
            pos += vn;
            if (fnum == target_field) {
                return (int64_t)((zz >> 1) ^ (uint64_t)(-(int64_t)(zz & 1ull)));
            }
        } else if (wt == 2u) {
            uint64_t slen = 0ull;
            size_t ln = mulk_pb_varint_dec(raw + pos, n - pos, &slen);
            if (ln == 0u || pos + ln + slen > n) break;
            pos += ln + (size_t)slen;
        } else {
            break;
        }
    }
    return def_val;
}

/* ============================================================================
 * 4. FlatBuffers-Style Zero-Copy Offset Frame (`MZCF`)
 * ============================================================================ */

/* Layout (little-endian): [magic 4B "MZCF"][slot0_i64 8B][slot1_i64 8B][f64_bits 8B][s0_off 2B][s0_len 2B][s1_off 2B][s1_len 2B] = 36B */
static inline void mulk_zc_put_u64_le(uint8_t* p, uint64_t v) {
    for (int i = 0; i < 8; ++i) p[i] = (uint8_t)((v >> (i * 8)) & 0xFFu);
}
static inline uint64_t mulk_zc_get_u64_le(const uint8_t* p) {
    uint64_t v = 0;
    for (int i = 0; i < 8; ++i) v |= ((uint64_t)p[i] << (i * 8));
    return v;
}

MULK_FMB_UNUSED static inline const char* mulk_zc_pack_hex(
    int64_t slot0, int64_t slot1, double val_f64, const char* str0, const char* str1
) {
    char* out = mulk_fmb_next_slot();
    const char* s0 = str0 ? str0 : "";
    const char* s1 = str1 ? str1 : "";
    size_t l0 = strlen(s0), l1 = strlen(s1);
    if (36u + l0 + l1 > 1800u) return out;
    uint8_t raw[1800];
    memcpy(raw, "MZCF", 4u);
    mulk_zc_put_u64_le(raw + 4, (uint64_t)slot0);
    mulk_zc_put_u64_le(raw + 12, (uint64_t)slot1);
    uint64_t fbits = 0ull;
    memcpy(&fbits, &val_f64, sizeof(fbits));
    mulk_zc_put_u64_le(raw + 20, fbits);
    uint16_t o0 = 36u, o1 = (uint16_t)(36u + l0);
    raw[28] = (uint8_t)(o0 & 0xFFu); raw[29] = (uint8_t)(o0 >> 8);
    raw[30] = (uint8_t)(l0 & 0xFFu); raw[31] = (uint8_t)(l0 >> 8);
    raw[32] = (uint8_t)(o1 & 0xFFu); raw[33] = (uint8_t)(o1 >> 8);
    raw[34] = (uint8_t)(l1 & 0xFFu); raw[35] = (uint8_t)(l1 >> 8);
    if (l0 > 0u) memcpy(raw + o0, s0, l0);
    if (l1 > 0u) memcpy(raw + o1, s1, l1);
    mulk_fmb_to_hex(raw, 36u + l0 + l1, out, MULK_FMB_BUF);
    return out;
}

MULK_FMB_UNUSED static inline int64_t mulk_zc_read_i64_hex(const char* hex, int64_t slot) {
    uint8_t raw[1800];
    size_t n = 0u;
    if (!mulk_fmb_from_hex(hex, raw, sizeof(raw), &n) || n < 36u || memcmp(raw, "MZCF", 4u) != 0) return -1;
    if (slot == 0) return (int64_t)mulk_zc_get_u64_le(raw + 4);
    if (slot == 1) return (int64_t)mulk_zc_get_u64_le(raw + 12);
    return -1;
}

MULK_FMB_UNUSED static inline double mulk_zc_read_f64_hex(const char* hex) {
    uint8_t raw[1800];
    size_t n = 0u;
    if (!mulk_fmb_from_hex(hex, raw, sizeof(raw), &n) || n < 36u || memcmp(raw, "MZCF", 4u) != 0) return 0.0;
    uint64_t bits = mulk_zc_get_u64_le(raw + 20);
    double d = 0.0;
    memcpy(&d, &bits, sizeof(d));
    return d;
}

MULK_FMB_UNUSED static inline const char* mulk_zc_read_str_hex(const char* hex, int64_t slot) {
    char* out = mulk_fmb_next_slot();
    uint8_t raw[1800];
    size_t n = 0u;
    if (!mulk_fmb_from_hex(hex, raw, sizeof(raw), &n) || n < 36u || memcmp(raw, "MZCF", 4u) != 0) return out;
    size_t base = (slot == 0) ? 28u : 32u;
    uint16_t off = (uint16_t)(raw[base] | ((uint16_t)raw[base + 1u] << 8));
    uint16_t len = (uint16_t)(raw[base + 2u] | ((uint16_t)raw[base + 3u] << 8));
    if ((size_t)off + (size_t)len > n) return out;
    size_t cp = (size_t)len < MULK_FMB_BUF - 1u ? (size_t)len : MULK_FMB_BUF - 1u;
    if (cp > 0u) memcpy(out, raw + off, cp);
    out[cp] = '\0';
    return out;
}

#endif // MULK_FMT_BIN_RT_H
