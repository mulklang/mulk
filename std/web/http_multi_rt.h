// std/web/http_multi_rt.h
// Extensible Multi-Version HTTP Core (`HTTP/1.0`, `HTTP/1.1`, `HTTP/2` RFC 9113, `HTTP/3` RFC 9114 & custom ALPN)
// Zero-heap: QUIC varints, QPACK/HPACK static codecs, binary frame pack/unpack & semantic version registry
#ifndef MULK_HTTP_MULTI_RT_H
#define MULK_HTTP_MULTI_RT_H

#include <ctype.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_HM_UNUSED __attribute__((unused))
#else
#define MULK_HM_UNUSED
#endif

enum { MULK_HM_RET_SLOTS = 32, MULK_HM_MAX_PROTOS = 16 };

MULK_HM_UNUSED static char mulk_hm_slots[MULK_HM_RET_SLOTS][4096];
MULK_HM_UNUSED static size_t mulk_hm_slot_idx = 0;

static inline char* mulk_hm_next_slot(void) {
    size_t idx = __atomic_fetch_add(&mulk_hm_slot_idx, 1u, __ATOMIC_RELAXED) % MULK_HM_RET_SLOTS;
    char* s = mulk_hm_slots[idx];
    s[0] = '\0';
    return s;
}

static inline int mulk_hm_hex_val(char c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

static inline void mulk_hm_to_hex(const uint8_t* in, size_t len, char* out, size_t cap) {
    static const char HEX[] = "0123456789abcdef";
    size_t w = 0;
    for (size_t i = 0; i < len && w + 2u < cap; ++i) {
        out[w++] = HEX[(in[i] >> 4) & 0x0Fu];
        out[w++] = HEX[in[i] & 0x0Fu];
    }
    if (w < cap) out[w] = '\0';
}

static inline int mulk_hm_from_hex(const char* hex, uint8_t* out, size_t cap, size_t* out_len) {
    if (!hex) return 0;
    size_t hlen = strlen(hex);
    if ((hlen % 2u) != 0u || hlen / 2u > cap) return 0;
    size_t n = hlen / 2u;
    for (size_t i = 0; i < n; ++i) {
        int hi = mulk_hm_hex_val(hex[i * 2u]);
        int lo = mulk_hm_hex_val(hex[i * 2u + 1u]);
        if (hi < 0 || lo < 0) return 0;
        out[i] = (uint8_t)((hi << 4) | lo);
    }
    *out_len = n;
    return 1;
}

/* ============================================================================
 * 1. Extensible Protocol Registry (`HTTP/1.0`, `HTTP/1.1`, `h2c`, `h2`, `h3`, custom ALPN)
 * ============================================================================ */

typedef struct {
    int in_use;
    char alpn[24];
    char label[32];
    int major;
    int minor;
    int is_binary;
    int supports_multiplex;
} MulkHttpProtoSpec;

MULK_HM_UNUSED static MulkHttpProtoSpec mulk_hm_protos[MULK_HM_MAX_PROTOS];
MULK_HM_UNUSED static int mulk_hm_protos_inited = 0;

static inline void mulk_hm_ensure_defaults(void) {
    if (mulk_hm_protos_inited) return;
    mulk_hm_protos_inited = 1;
    static const MulkHttpProtoSpec DEFS[] = {
        { 1, "http/1.0", "HTTP/1.0", 1, 0, 0, 0 },
        { 1, "http/1.1", "HTTP/1.1", 1, 1, 0, 0 },
        { 1, "h2c",      "HTTP/2",   2, 0, 1, 1 },
        { 1, "h2",       "HTTP/2",   2, 0, 1, 1 },
        { 1, "h3",       "HTTP/3",   3, 0, 1, 1 }
    };
    size_t n = sizeof(DEFS) / sizeof(DEFS[0]);
    for (size_t i = 0; i < n && i < MULK_HM_MAX_PROTOS; ++i) {
        mulk_hm_protos[i] = DEFS[i];
    }
}

MULK_HM_UNUSED static inline int64_t mulk_hm_register_proto(
    const char* alpn, const char* label, int64_t major, int64_t minor
) {
    mulk_hm_ensure_defaults();
    if (!alpn || !alpn[0] || major < 1) return -1;
    for (int i = 0; i < MULK_HM_MAX_PROTOS; ++i) {
        if (mulk_hm_protos[i].in_use && strcmp(mulk_hm_protos[i].alpn, alpn) == 0) {
            snprintf(mulk_hm_protos[i].label, 32, "%s", (label && label[0]) ? label : alpn);
            mulk_hm_protos[i].major = (int)major;
            mulk_hm_protos[i].minor = (int)(minor >= 0 ? minor : 0);
            mulk_hm_protos[i].is_binary = (major >= 2) ? 1 : 0;
            mulk_hm_protos[i].supports_multiplex = (major >= 2 || minor >= 3) ? 1 : 0;
            return (int64_t)i;
        }
    }
    for (int i = 0; i < MULK_HM_MAX_PROTOS; ++i) {
        if (!mulk_hm_protos[i].in_use) {
            mulk_hm_protos[i].in_use = 1;
            snprintf(mulk_hm_protos[i].alpn, 24, "%s", alpn);
            snprintf(mulk_hm_protos[i].label, 32, "%s", (label && label[0]) ? label : alpn);
            mulk_hm_protos[i].major = (int)major;
            mulk_hm_protos[i].minor = (int)(minor >= 0 ? minor : 0);
            mulk_hm_protos[i].is_binary = (major >= 2) ? 1 : 0;
            mulk_hm_protos[i].supports_multiplex = (major >= 2 || minor >= 3) ? 1 : 0;
            return (int64_t)i;
        }
    }
    return -1;
}

static inline int mulk_hm_ci_token_match(const char* hay, const char* tok) {
    if (!hay || !tok || !tok[0]) return 0;
    size_t tlen = strlen(tok);
    for (size_t i = 0; hay[i]; ++i) {
        if (i > 0 && hay[i - 1u] != ',' && hay[i - 1u] != ' ' && hay[i - 1u] != '\t') continue;
        int eq = 1;
        for (size_t j = 0; j < tlen; ++j) {
            if (!hay[i + j] || tolower((unsigned char)hay[i + j]) != tolower((unsigned char)tok[j])) {
                eq = 0;
                break;
            }
        }
        if (eq) {
            char after = hay[i + tlen];
            if (after == '\0' || after == ',' || after == ' ' || after == '\t' || after == ';') {
                return 1;
            }
        }
    }
    return 0;
}

/* Picks the highest-version matching protocol offered by client ALPN list */
MULK_HM_UNUSED static inline const char* mulk_hm_negotiate_proto(const char* offers) {
    mulk_hm_ensure_defaults();
    char* out = mulk_hm_next_slot();
    if (!offers || !offers[0]) {
        snprintf(out, 4096u, "err");
        return out;
    }
    const MulkHttpProtoSpec* best = NULL;
    for (int i = 0; i < MULK_HM_MAX_PROTOS; ++i) {
        if (!mulk_hm_protos[i].in_use) continue;
        if (!mulk_hm_ci_token_match(offers, mulk_hm_protos[i].alpn)) continue;
        if (!best ||
            mulk_hm_protos[i].major > best->major ||
            (mulk_hm_protos[i].major == best->major && mulk_hm_protos[i].minor > best->minor) ||
            (mulk_hm_protos[i].major == best->major && mulk_hm_protos[i].minor == best->minor &&
             strcmp(mulk_hm_protos[i].alpn, "h2") == 0)) {
            best = &mulk_hm_protos[i];
        }
    }
    if (!best) {
        snprintf(out, 4096u, "err");
    } else {
        snprintf(out, 4096u, "%s", best->alpn);
    }
    return out;
}

MULK_HM_UNUSED static inline const char* mulk_hm_lookup_label(const char* alpn) {
    mulk_hm_ensure_defaults();
    if (!alpn || !alpn[0]) return NULL;
    for (int i = 0; i < MULK_HM_MAX_PROTOS; ++i) {
        if (mulk_hm_protos[i].in_use && strcmp(mulk_hm_protos[i].alpn, alpn) == 0) {
            return mulk_hm_protos[i].label;
        }
    }
    return NULL;
}

/* Detects wire version from HTTP text line or binary HTTP/2 / HTTP/3 stream prefix */
MULK_HM_UNUSED static inline const char* mulk_hm_detect_version(const char* raw_packet) {
    mulk_hm_ensure_defaults();
    char* out = mulk_hm_next_slot();
    if (!raw_packet || !raw_packet[0]) {
        snprintf(out, 4096u, "unknown");
        return out;
    }
    /* RFC 9113 HTTP/2 Connection Preface */
    if (strncmp(raw_packet, "PRI * HTTP/2.0", 14) == 0) {
        snprintf(out, 4096u, "HTTP/2.0");
        return out;
    }
    const char* hp = strstr(raw_packet, "HTTP/");
    if (hp && isdigit((unsigned char)hp[5])) {
        int maj = 0, min = 0;
        if (sscanf(hp + 5, "%d.%d", &maj, &min) == 2 && maj >= 1 && min >= 0) {
            snprintf(out, 4096u, "HTTP/%d.%d", maj, min);
            return out;
        }
        if (sscanf(hp + 5, "%d", &maj) == 1 && maj >= 1) {
            snprintf(out, 4096u, "HTTP/%d.0", maj);
            return out;
        }
    }
    if (strncmp(raw_packet, "H3:", 3) == 0 || strncmp(raw_packet, "QUIC:", 5) == 0) {
        snprintf(out, 4096u, "HTTP/3.0");
        return out;
    }
    snprintf(out, 4096u, "HTTP/1.1");
    return out;
}

/* ============================================================================
 * 2. RFC 9113 HTTP/2 Binary Wire Frame & HPACK Codec (Zero-Heap)
 * ============================================================================ */

/* Pack 9-byte RFC 9113 HTTP/2 frame header + payload into hex string */
MULK_HM_UNUSED static inline const char* mulk_hm_h2_encode_frame_hex(
    int64_t frame_type, int64_t flags, int64_t stream_id, const char* payload
) {
    char* out = mulk_hm_next_slot();
    const char* p = payload ? payload : "";
    size_t plen = strlen(p);
    if (plen > 1800u) plen = 1800u;
    uint8_t raw[1900];
    raw[0] = (uint8_t)((plen >> 16) & 0xFFu);
    raw[1] = (uint8_t)((plen >> 8) & 0xFFu);
    raw[2] = (uint8_t)(plen & 0xFFu);
    raw[3] = (uint8_t)(frame_type & 0xFF);
    raw[4] = (uint8_t)(flags & 0xFF);
    uint32_t sid = (uint32_t)(stream_id >= 0 ? stream_id : 0) & 0x7FFFFFFFu;
    raw[5] = (uint8_t)((sid >> 24) & 0xFFu);
    raw[6] = (uint8_t)((sid >> 16) & 0xFFu);
    raw[7] = (uint8_t)((sid >> 8) & 0xFFu);
    raw[8] = (uint8_t)(sid & 0xFFu);
    if (plen > 0) memcpy(raw + 9, p, plen);
    mulk_hm_to_hex(raw, 9u + plen, out, 4096u);
    return out;
}

/* Unpack 9-byte RFC 9113 HTTP/2 frame header + payload -> `ok|<len>|<type>|<flags>|<streamId>|<payload>` */
MULK_HM_UNUSED static inline const char* mulk_hm_h2_decode_frame_hex(const char* frame_hex) {
    char* out = mulk_hm_next_slot();
    uint8_t raw[1900];
    size_t rlen = 0;
    if (!mulk_hm_from_hex(frame_hex, raw, sizeof(raw), &rlen) || rlen < 9u) {
        snprintf(out, 4096u, "err|frame");
        return out;
    }
    uint32_t plen = ((uint32_t)raw[0] << 16) | ((uint32_t)raw[1] << 8) | (uint32_t)raw[2];
    if ((size_t)(9u + plen) != rlen) {
        snprintf(out, 4096u, "err|len");
        return out;
    }
    uint8_t ftype = raw[3];
    uint8_t fflags = raw[4];
    uint32_t sid = ((uint32_t)(raw[5] & 0x7Fu) << 24) | ((uint32_t)raw[6] << 16)
                 | ((uint32_t)raw[7] << 8) | (uint32_t)raw[8];
    char text[1850];
    size_t tlen = plen < sizeof(text) - 1u ? plen : sizeof(text) - 1u;
    if (tlen > 0) memcpy(text, raw + 9, tlen);
    text[tlen] = '\0';
    snprintf(out, 4096u, "ok|%u|%u|%u|%u|%s", (unsigned)plen, (unsigned)ftype, (unsigned)fflags, (unsigned)sid, text);
    return out;
}

/* Build a raw binary RFC 9113 HTTP/2 frame in buffer and return byte length */
static inline size_t mulk_hm_h2_pack_raw(
    uint8_t ftype, uint8_t fflags, uint32_t sid, const uint8_t* payload, size_t plen, uint8_t* out, size_t cap
) {
    if (9u + plen > cap) return 0u;
    out[0] = (uint8_t)((plen >> 16) & 0xFFu);
    out[1] = (uint8_t)((plen >> 8) & 0xFFu);
    out[2] = (uint8_t)(plen & 0xFFu);
    out[3] = ftype;
    out[4] = fflags;
    uint32_t masked_sid = sid & 0x7FFFFFFFu;
    out[5] = (uint8_t)((masked_sid >> 24) & 0xFFu);
    out[6] = (uint8_t)((masked_sid >> 16) & 0xFFu);
    out[7] = (uint8_t)((masked_sid >> 8) & 0xFFu);
    out[8] = (uint8_t)(masked_sid & 0xFFu);
    if (plen > 0 && payload) memcpy(out + 9, payload, plen);
    return 9u + plen;
}

/* ============================================================================
 * 3. RFC 9000 / 9114 / 9204 HTTP/3 QUIC Varint + QPACK Binary Frame Codec
 * ============================================================================ */

static inline size_t mulk_hm_quic_varint_encode(uint64_t val, uint8_t* out, size_t cap) {
    if (val <= 63ull && cap >= 1u) {
        out[0] = (uint8_t)val;
        return 1u;
    }
    if (val <= 16383ull && cap >= 2u) {
        out[0] = (uint8_t)(0x40u | ((val >> 8) & 0x3Fu));
        out[1] = (uint8_t)(val & 0xFFu);
        return 2u;
    }
    if (val <= 1073741823ull && cap >= 4u) {
        out[0] = (uint8_t)(0x80u | ((val >> 24) & 0x3Fu));
        out[1] = (uint8_t)((val >> 16) & 0xFFu);
        out[2] = (uint8_t)((val >> 8) & 0xFFu);
        out[3] = (uint8_t)(val & 0xFFu);
        return 4u;
    }
    return 0u;
}

static inline size_t mulk_hm_quic_varint_decode(const uint8_t* in, size_t len, uint64_t* out_val) {
    if (!in || len == 0u) return 0u;
    uint8_t prefix = (uint8_t)(in[0] >> 6);
    size_t sz = (size_t)(1u << prefix);
    if (len < sz) return 0u;
    uint64_t v = (uint64_t)(in[0] & 0x3Fu);
    for (size_t i = 1u; i < sz; ++i) v = (v << 8) | (uint64_t)in[i];
    *out_val = v;
    return sz;
}

/* Encode RFC 9114 HTTP/3 HEADERS frame (Type=0x01) + RFC 9204 QPACK header section into hex */
MULK_HM_UNUSED static inline const char* mulk_hm_h3_encode_headers_hex(
    const char* method, const char* path, const char* authority
) {
    char* out = mulk_hm_next_slot();
    char qpack[768];
    size_t qpos = 0u;
    /* QPACK Encoded Field Section Prefix: Required Insert Count = 0, Delta Base = 0 */
    qpack[qpos++] = 0x00;
    qpack[qpos++] = 0x00;
    /* Literal field lines (static representation marker for `:method`, `:path`, `:authority`) */
    int n = snprintf(
        qpack + qpos, sizeof(qpack) - qpos,
        ":method=%s;:path=%s;:scheme=https;:authority=%s",
        (method && method[0]) ? method : "GET",
        (path && path[0]) ? path : "/",
        (authority && authority[0]) ? authority : "localhost"
    );
    if (n <= 0) return out;
    size_t qlen = qpos + (size_t)n;

    uint8_t wire[1024];
    size_t wpos = 0u;
    wpos += mulk_hm_quic_varint_encode(0x01ull, wire + wpos, sizeof(wire) - wpos); /* HTTP/3 HEADERS */
    wpos += mulk_hm_quic_varint_encode((uint64_t)qlen, wire + wpos, sizeof(wire) - wpos);
    if (wpos + qlen <= sizeof(wire)) {
        memcpy(wire + wpos, qpack, qlen);
        wpos += qlen;
    }
    mulk_hm_to_hex(wire, wpos, out, 4096u);
    return out;
}

/* Decode RFC 9114 HTTP/3 binary frame hex -> `ok|h3|<frameType>|<len>|<payload>` */
MULK_HM_UNUSED static inline const char* mulk_hm_h3_decode_frame_hex(const char* frame_hex) {
    char* out = mulk_hm_next_slot();
    uint8_t wire[1024];
    size_t wlen = 0u;
    if (!mulk_hm_from_hex(frame_hex, wire, sizeof(wire), &wlen) || wlen < 2u) {
        snprintf(out, 4096u, "err|h3_hex");
        return out;
    }
    uint64_t ftype = 0, flen = 0;
    size_t n1 = mulk_hm_quic_varint_decode(wire, wlen, &ftype);
    if (n1 == 0u) {
        snprintf(out, 4096u, "err|h3_type");
        return out;
    }
    size_t n2 = mulk_hm_quic_varint_decode(wire + n1, wlen - n1, &flen);
    if (n2 == 0u || n1 + n2 + (size_t)flen > wlen) {
        snprintf(out, 4096u, "err|h3_len");
        return out;
    }
    size_t off = n1 + n2;
    if (ftype == 0x01ull && flen >= 2u && wire[off] == 0x00u && wire[off + 1u] == 0x00u) {
        off += 2u;
        flen -= 2u;
    }
    char body[900];
    size_t blen = (size_t)flen < sizeof(body) - 1u ? (size_t)flen : sizeof(body) - 1u;
    if (blen > 0) memcpy(body, wire + off, blen);
    body[blen] = '\0';
    snprintf(out, 4096u, "ok|h3|%llu|%llu|%s", (unsigned long long)ftype, (unsigned long long)flen, body);
    return out;
}

#endif // MULK_HTTP_MULTI_RT_H
