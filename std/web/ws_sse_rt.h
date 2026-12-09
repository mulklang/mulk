// std/web/ws_sse_rt.h
// Zero-heap RFC 6455 Native WebSocket (SHA-1 + Base64 + binary frame mux/unmask + TCP sockets)
// & Server-Sent Events (SSE / `text/event-stream` framing, `Last-Event-ID` ring replay, TCP push)
#ifndef MULK_WS_SSE_RT_H
#define MULK_WS_SSE_RT_H

#include "std/core/win_posix_compat.h"
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_WSSSE_UNUSED __attribute__((unused))
#else
#define MULK_WSSSE_UNUSED
#endif

/* ============================================================================
 * 1. Zero-Heap FIPS 180-4 SHA-1 & RFC 4648 Base64 (for RFC 6455 Sec-WebSocket-Accept)
 * ============================================================================ */

static inline uint32_t mulk_ws_rotl32(uint32_t x, uint32_t n) {
    return (x << n) | (x >> (32u - n));
}

MULK_WSSSE_UNUSED static inline void mulk_sha1_bytes(
    const uint8_t* data, size_t len, uint8_t out_digest[20]
) {
    uint32_t h0 = 0x67452301u;
    uint32_t h1 = 0xEFCDAB89u;
    uint32_t h2 = 0x98BADCFEu;
    uint32_t h3 = 0x10325476u;
    uint32_t h4 = 0xC3D2E1F0u;

    size_t bit_len_bytes = len;
    size_t padded_len = ((len + 9u + 63u) / 64u) * 64u;
    uint8_t block[64];

    for (size_t offset = 0; offset < padded_len; offset += 64u) {
        memset(block, 0, sizeof(block));
        for (size_t i = 0; i < 64u; ++i) {
            size_t idx = offset + i;
            if (idx < bit_len_bytes) {
                block[i] = data[idx];
            } else if (idx == bit_len_bytes) {
                block[i] = 0x80u;
            }
        }
        if (offset + 64u == padded_len) {
            uint64_t total_bits = (uint64_t)bit_len_bytes * 8ull;
            for (int b = 0; b < 8; ++b) {
                block[63 - b] = (uint8_t)((total_bits >> (b * 8)) & 0xFFu);
            }
        }

        uint32_t w[80];
        for (int i = 0; i < 16; ++i) {
            w[i] = ((uint32_t)block[i * 4] << 24)
                 | ((uint32_t)block[i * 4 + 1] << 16)
                 | ((uint32_t)block[i * 4 + 2] << 8)
                 | ((uint32_t)block[i * 4 + 3]);
        }
        for (int i = 16; i < 80; ++i) {
            w[i] = mulk_ws_rotl32(w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16], 1u);
        }

        uint32_t a = h0, b = h1, c = h2, d = h3, e = h4;
        for (int i = 0; i < 80; ++i) {
            uint32_t f = 0, k = 0;
            if (i < 20) {
                f = (b & c) | ((~b) & d);
                k = 0x5A827999u;
            } else if (i < 40) {
                f = b ^ c ^ d;
                k = 0x6ED9EBA1u;
            } else if (i < 60) {
                f = (b & c) | (b & d) | (c & d);
                k = 0x8F1BBCDCu;
            } else {
                f = b ^ c ^ d;
                k = 0xCA62C1D6u;
            }
            uint32_t temp = mulk_ws_rotl32(a, 5u) + f + e + k + w[i];
            e = d;
            d = c;
            c = mulk_ws_rotl32(b, 30u);
            b = a;
            a = temp;
        }
        h0 += a;
        h1 += b;
        h2 += c;
        h3 += d;
        h4 += e;
    }

    uint32_t hs[5] = { h0, h1, h2, h3, h4 };
    for (int i = 0; i < 5; ++i) {
        out_digest[i * 4 + 0] = (uint8_t)((hs[i] >> 24) & 0xFFu);
        out_digest[i * 4 + 1] = (uint8_t)((hs[i] >> 16) & 0xFFu);
        out_digest[i * 4 + 2] = (uint8_t)((hs[i] >> 8) & 0xFFu);
        out_digest[i * 4 + 3] = (uint8_t)(hs[i] & 0xFFu);
    }
}

MULK_WSSSE_UNUSED static inline size_t mulk_b64_std_encode(
    const uint8_t* in, size_t len, char* out, size_t cap
) {
    static const char T[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    size_t pos = 0;
    for (size_t i = 0; i < len; i += 3u) {
        uint32_t a = in[i];
        uint32_t b = (i + 1u < len) ? in[i + 1u] : 0u;
        uint32_t c = (i + 2u < len) ? in[i + 2u] : 0u;
        uint32_t trip = (a << 16) | (b << 8) | c;
        if (pos + 4u >= cap) break;
        out[pos++] = T[(trip >> 18) & 63u];
        out[pos++] = T[(trip >> 12) & 63u];
        out[pos++] = (i + 1u < len) ? T[(trip >> 6) & 63u] : '=';
        out[pos++] = (i + 2u < len) ? T[trip & 63u] : '=';
    }
    if (pos < cap) out[pos] = '\0';
    return pos;
}

enum { MULK_WS_RET_SLOTS = 32 };
MULK_WSSSE_UNUSED static char mulk_ws_slots[MULK_WS_RET_SLOTS][4096];
MULK_WSSSE_UNUSED static size_t mulk_ws_slot_idx = 0;

static inline char* mulk_ws_next_slot(void) {
    size_t idx = __atomic_fetch_add(&mulk_ws_slot_idx, 1u, __ATOMIC_RELAXED) % MULK_WS_RET_SLOTS;
    char* s = mulk_ws_slots[idx];
    s[0] = '\0';
    return s;
}

static inline int mulk_ws_ascii_lower(int ch) {
    return (ch >= 'A' && ch <= 'Z') ? (ch + ('a' - 'A')) : ch;
}

static inline const char* mulk_ws_find_ci(const char* haystack, const char* needle) {
    if (!haystack || !needle || !needle[0]) return NULL;
    size_t nlen = strlen(needle);
    for (size_t i = 0; haystack[i]; ++i) {
        size_t j = 0;
        while (j < nlen && haystack[i + j] &&
               mulk_ws_ascii_lower((unsigned char)haystack[i + j]) ==
               mulk_ws_ascii_lower((unsigned char)needle[j])) {
            ++j;
        }
        if (j == nlen) return haystack + i;
    }
    return NULL;
}

/* Extract header value into out (single line, trimmed), returns 1 if found */
static inline int mulk_ws_extract_header(
    const char* raw_http, const char* header_name, char* out, size_t cap
) {
    if (!raw_http || !header_name || !out || cap == 0) return 0;
    out[0] = '\0';
    const char* p = raw_http;
    size_t hlen = strlen(header_name);
    while (*p) {
        const char* line_end = strstr(p, "\r\n");
        size_t line_len = line_end ? (size_t)(line_end - p) : strlen(p);
        if (line_len == 0) break;
        if (line_len > hlen && p[hlen] == ':') {
            int eq = 1;
            for (size_t i = 0; i < hlen; ++i) {
                if (mulk_ws_ascii_lower((unsigned char)p[i]) !=
                    mulk_ws_ascii_lower((unsigned char)header_name[i])) {
                    eq = 0;
                    break;
                }
            }
            if (eq) {
                size_t k = hlen + 1u;
                while (k < line_len && (p[k] == ' ' || p[k] == '\t')) ++k;
                size_t vlen = (line_len > k) ? (line_len - k) : 0u;
                while (vlen > 0 && (p[k + vlen - 1u] == ' ' || p[k + vlen - 1u] == '\t')) --vlen;
                if (vlen >= cap) vlen = cap - 1u;
                if (vlen > 0) memcpy(out, p + k, vlen);
                out[vlen] = '\0';
                return 1;
            }
        }
        if (!line_end) break;
        p = line_end + 2;
    }
    return 0;
}

static inline void mulk_ws_accept_key_into(const char* client_key, char* out, size_t out_cap) {
    if (!out || out_cap == 0) return;
    out[0] = '\0';
    if (!client_key || !client_key[0]) return;
    size_t klen = strlen(client_key);
    if (klen > 128u) return;
    static const char GUID[] = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
    char concat[256];
    int cn = snprintf(concat, sizeof(concat), "%s%s", client_key, GUID);
    if (cn <= 0 || (size_t)cn >= sizeof(concat)) return;
    uint8_t digest[20];
    mulk_sha1_bytes((const uint8_t*)concat, (size_t)cn, digest);
    mulk_b64_std_encode(digest, 20u, out, out_cap);
}

MULK_WSSSE_UNUSED static inline const char* mulk_ws_accept_key(const char* client_key) {
    char* out = mulk_ws_next_slot();
    mulk_ws_accept_key_into(client_key, out, 4096u);
    return out;
}

MULK_WSSSE_UNUSED static inline const char* mulk_ws_handshake_response(const char* raw_http_req) {
    char* out = mulk_ws_next_slot();
    if (!raw_http_req || strncmp(raw_http_req, "GET ", 4) != 0) {
        snprintf(out, 4096u, "HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n");
        return out;
    }
    char upgrade[64], conn[128], key[128], ver[32];
    if (!mulk_ws_extract_header(raw_http_req, "Upgrade", upgrade, sizeof(upgrade)) ||
        mulk_ws_find_ci(upgrade, "websocket") == NULL) {
        snprintf(out, 4096u, "HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n");
        return out;
    }
    if (!mulk_ws_extract_header(raw_http_req, "Connection", conn, sizeof(conn)) ||
        mulk_ws_find_ci(conn, "upgrade") == NULL) {
        snprintf(out, 4096u, "HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n");
        return out;
    }
    if (!mulk_ws_extract_header(raw_http_req, "Sec-WebSocket-Key", key, sizeof(key)) ||
        strlen(key) < 16u || strlen(key) > 64u) {
        snprintf(out, 4096u, "HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n");
        return out;
    }
    if (mulk_ws_extract_header(raw_http_req, "Sec-WebSocket-Version", ver, sizeof(ver)) &&
        strcmp(ver, "13") != 0) {
        snprintf(out, 4096u, "HTTP/1.1 426 Upgrade Required\r\nSec-WebSocket-Version: 13\r\nConnection: close\r\n\r\n");
        return out;
    }
    char accept_k[64];
    mulk_ws_accept_key_into(key, accept_k, sizeof(accept_k));
    snprintf(
        out, 4096u,
        "HTTP/1.1 101 Switching Protocols\r\n"
        "Upgrade: websocket\r\n"
        "Connection: Upgrade\r\n"
        "Sec-WebSocket-Accept: %s\r\n"
        "\r\n",
        accept_k
    );
    return out;
}

MULK_WSSSE_UNUSED static inline int64_t mulk_ws_verify_handshake_resp(
    const char* client_key, const char* raw_resp
) {
    if (!client_key || !raw_resp) return 0;
    if (strstr(raw_resp, "101 ") == NULL) return 0;
    char accept_hdr[128], expected[64];
    if (!mulk_ws_extract_header(raw_resp, "Sec-WebSocket-Accept", accept_hdr, sizeof(accept_hdr))) {
        return 0;
    }
    mulk_ws_accept_key_into(client_key, expected, sizeof(expected));
    return strcmp(accept_hdr, expected) == 0 ? 1 : 0;
}

/* ============================================================================
 * 2. RFC 6455 Binary Wire Frame Encoder / Decoder (Hex & Raw Bytes)
 * ============================================================================ */

static inline int mulk_ws_pack_raw_frame(
    uint8_t opcode, int fin, uint32_t mask_key,
    const uint8_t* payload, size_t plen,
    uint8_t* out_frame, size_t out_cap
) {
    if (plen > 1800u) return -1;
    size_t hdr = 2u;
    if (plen >= 126u) hdr += 2u;
    if (mask_key != 0u) hdr += 4u;
    if (hdr + plen > out_cap) return -1;

    out_frame[0] = (uint8_t)((fin ? 0x80u : 0x00u) | (opcode & 0x0Fu));
    uint8_t mbit = (mask_key != 0u) ? 0x80u : 0x00u;
    size_t pos = 2u;
    if (plen < 126u) {
        out_frame[1] = (uint8_t)(mbit | (uint8_t)plen);
    } else {
        out_frame[1] = (uint8_t)(mbit | 126u);
        out_frame[2] = (uint8_t)((plen >> 8) & 0xFFu);
        out_frame[3] = (uint8_t)(plen & 0xFFu);
        pos = 4u;
    }

    uint8_t mask[4] = { 0, 0, 0, 0 };
    if (mask_key != 0u) {
        mask[0] = (uint8_t)((mask_key >> 24) & 0xFFu);
        mask[1] = (uint8_t)((mask_key >> 16) & 0xFFu);
        mask[2] = (uint8_t)((mask_key >> 8) & 0xFFu);
        mask[3] = (uint8_t)(mask_key & 0xFFu);
        memcpy(out_frame + pos, mask, 4u);
        pos += 4u;
    }
    for (size_t i = 0; i < plen; ++i) {
        uint8_t b = payload ? payload[i] : 0u;
        out_frame[pos + i] = (mask_key != 0u) ? (uint8_t)(b ^ mask[i & 3u]) : b;
    }
    return (int)(pos + plen);
}

static inline int mulk_ws_unpack_raw_frame(
    const uint8_t* frame, size_t flen,
    uint8_t* out_opcode, int* out_fin, int* out_masked,
    uint8_t* out_payload, size_t payload_cap, size_t* out_plen, size_t* out_consumed
) {
    if (!frame || flen < 2u) return 0; /* incomplete */
    uint8_t b0 = frame[0];
    uint8_t b1 = frame[1];
    int fin = (b0 & 0x80u) ? 1 : 0;
    uint8_t opcode = (uint8_t)(b0 & 0x0Fu);
    int masked = (b1 & 0x80u) ? 1 : 0;
    uint64_t plen = (uint64_t)(b1 & 0x7Fu);
    size_t pos = 2u;

    if (plen == 126u) {
        if (flen < pos + 2u) return 0;
        plen = ((uint64_t)frame[pos] << 8) | (uint64_t)frame[pos + 1u];
        pos += 2u;
    } else if (plen == 127u) {
        if (flen < pos + 8u) return 0;
        plen = 0;
        for (int k = 0; k < 8; ++k) plen = (plen << 8) | (uint64_t)frame[pos + (size_t)k];
        pos += 8u;
    }
    if (plen > (uint64_t)(payload_cap > 0 ? payload_cap - 1u : 0u)) return -1;

    uint8_t mask[4] = { 0, 0, 0, 0 };
    if (masked) {
        if (flen < pos + 4u) return 0;
        memcpy(mask, frame + pos, 4u);
        pos += 4u;
    }
    if (flen < pos + (size_t)plen) return 0; /* need more bytes */

    for (size_t i = 0; i < (size_t)plen; ++i) {
        uint8_t b = frame[pos + i];
        out_payload[i] = masked ? (uint8_t)(b ^ mask[i & 3u]) : b;
    }
    out_payload[(size_t)plen] = '\0';
    *out_opcode = opcode;
    *out_fin = fin;
    *out_masked = masked;
    *out_plen = (size_t)plen;
    *out_consumed = pos + (size_t)plen;
    return 1;
}

MULK_WSSSE_UNUSED static inline const char* mulk_ws_encode_frame_hex(
    int64_t opcode, int64_t fin, int64_t mask_key, const char* payload
) {
    char* out = mulk_ws_next_slot();
    const char* p = payload ? payload : "";
    size_t plen = strlen(p);
    uint8_t raw[1900];
    int rlen = mulk_ws_pack_raw_frame(
        (uint8_t)(opcode & 0x0F), fin != 0 ? 1 : 0, (uint32_t)mask_key,
        (const uint8_t*)p, plen, raw, sizeof(raw)
    );
    if (rlen < 0) return out;
    static const char HEX[] = "0123456789abcdef";
    size_t pos = 0;
    for (int i = 0; i < rlen && pos + 2u < 4096u; ++i) {
        out[pos++] = HEX[(raw[i] >> 4) & 0x0Fu];
        out[pos++] = HEX[raw[i] & 0x0Fu];
    }
    out[pos] = '\0';
    return out;
}

MULK_WSSSE_UNUSED static inline const char* mulk_ws_build_close_hex(
    int64_t code, const char* reason, int64_t mask_key
) {
    char* out = mulk_ws_next_slot();
    uint8_t payload[128];
    payload[0] = (uint8_t)(((uint16_t)code >> 8) & 0xFFu);
    payload[1] = (uint8_t)((uint16_t)code & 0xFFu);
    size_t rlen = reason ? strlen(reason) : 0u;
    if (rlen > 120u) rlen = 120u;
    if (rlen > 0) memcpy(payload + 2, reason, rlen);
    uint8_t raw[160];
    int flen = mulk_ws_pack_raw_frame(0x8u, 1, (uint32_t)mask_key, payload, 2u + rlen, raw, sizeof(raw));
    if (flen < 0) return out;
    static const char HEX[] = "0123456789abcdef";
    size_t pos = 0;
    for (int i = 0; i < flen && pos + 2u < 4096u; ++i) {
        out[pos++] = HEX[(raw[i] >> 4) & 0x0Fu];
        out[pos++] = HEX[raw[i] & 0x0Fu];
    }
    out[pos] = '\0';
    return out;
}

static inline int mulk_ws_hex_val(char c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

MULK_WSSSE_UNUSED static inline const char* mulk_ws_decode_frame_hex(const char* frame_hex) {
    char* out = mulk_ws_next_slot();
    if (!frame_hex) {
        snprintf(out, 4096u, "err|null");
        return out;
    }
    size_t hlen = strlen(frame_hex);
    if (hlen < 4u || (hlen % 2u) != 0u || hlen > 3800u) {
        snprintf(out, 4096u, "err|len");
        return out;
    }
    uint8_t raw[1900];
    size_t rlen = hlen / 2u;
    for (size_t i = 0; i < rlen; ++i) {
        int hi = mulk_ws_hex_val(frame_hex[i * 2u]);
        int lo = mulk_ws_hex_val(frame_hex[i * 2u + 1u]);
        if (hi < 0 || lo < 0) {
            snprintf(out, 4096u, "err|hex");
            return out;
        }
        raw[i] = (uint8_t)((hi << 4) | lo);
    }
    uint8_t opcode = 0;
    int fin = 0, masked = 0;
    uint8_t payload[1900];
    size_t plen = 0, consumed = 0;
    int rc = mulk_ws_unpack_raw_frame(raw, rlen, &opcode, &fin, &masked, payload, sizeof(payload), &plen, &consumed);
    if (rc <= 0) {
        snprintf(out, 4096u, "err|frame");
        return out;
    }
    if (opcode == 0x8u && plen >= 2u) {
        uint16_t close_code = ((uint16_t)payload[0] << 8) | (uint16_t)payload[1];
        snprintf(out, 4096u, "ok|%u|%d|%d|%u:%s", (unsigned)opcode, fin, masked, (unsigned)close_code, (const char*)(payload + 2));
        return out;
    }
    snprintf(out, 4096u, "ok|%u|%d|%d|%s", (unsigned)opcode, fin, masked, (const char*)payload);
    return out;
}

/* ============================================================================
 * 3. Zero-Heap WebSocket Channels (`MulkWsChannel[16]`): In-Memory & Live POSIX TCP
 * ============================================================================ */

enum { MULK_WS_MAX_CHANNELS = 16, MULK_WS_Q_CAP = 16, MULK_WS_MSG_CAP = 512 };

typedef struct {
    int in_use;
    int is_open;
    int fd;
    int is_client;
    char route[128];
    char queue[MULK_WS_Q_CAP][MULK_WS_MSG_CAP];
    size_t q_head;
    size_t q_tail;
    size_t q_count;
    int64_t ping_count;
    int64_t pong_count;
    int64_t close_code;
} MulkWsChannel;

MULK_WSSSE_UNUSED static MulkWsChannel mulk_ws_channels[MULK_WS_MAX_CHANNELS];

static inline int64_t mulk_ws_alloc_channel(const char* route_path, int fd, int is_client) {
    for (int i = 0; i < MULK_WS_MAX_CHANNELS; ++i) {
        if (!mulk_ws_channels[i].in_use) {
            memset(&mulk_ws_channels[i], 0, sizeof(MulkWsChannel));
            mulk_ws_channels[i].in_use = 1;
            mulk_ws_channels[i].is_open = 1;
            mulk_ws_channels[i].fd = fd;
            mulk_ws_channels[i].is_client = is_client;
            snprintf(mulk_ws_channels[i].route, sizeof(mulk_ws_channels[i].route), "%s", route_path ? route_path : "/ws");
            return (int64_t)i;
        }
    }
    return -1;
}

MULK_WSSSE_UNUSED static inline int64_t mulk_ws_channel_open(const char* route_path) {
    return mulk_ws_alloc_channel(route_path, -1, 0);
}

MULK_WSSSE_UNUSED static inline int64_t mulk_ws_send_text(int64_t ch, const char* text) {
    if (ch < 0 || ch >= MULK_WS_MAX_CHANNELS) return -1;
    MulkWsChannel* c = &mulk_ws_channels[ch];
    if (!c->in_use || !c->is_open || !text) return -1;

    if (c->fd >= 0) {
        uint8_t wire[1900];
        uint32_t mask = c->is_client ? 0xA55AF00Du : 0u;
        int wlen = mulk_ws_pack_raw_frame(0x1u, 1, mask, (const uint8_t*)text, strlen(text), wire, sizeof(wire));
        if (wlen < 0) return -1;
        size_t sent = 0;
        while (sent < (size_t)wlen) {
            ssize_t n = mulk_compat_sock_send(c->fd, wire + sent, (size_t)wlen - sent, 0);
            if (n <= 0) return -1;
            sent += (size_t)n;
        }
        return (int64_t)strlen(text);
    }

    if (c->q_count >= MULK_WS_Q_CAP) return -1;
    snprintf(c->queue[c->q_tail], MULK_WS_MSG_CAP, "%s", text);
    c->q_tail = (c->q_tail + 1u) % MULK_WS_Q_CAP;
    c->q_count++;
    return (int64_t)strlen(text);
}

MULK_WSSSE_UNUSED static inline const char* mulk_ws_recv_text(int64_t ch) {
    char* out = mulk_ws_next_slot();
    if (ch < 0 || ch >= MULK_WS_MAX_CHANNELS) return out;
    MulkWsChannel* c = &mulk_ws_channels[ch];
    if (!c->in_use) return out;

    if (c->fd >= 0) {
        uint8_t buf[1900];
        size_t got = 0;
        for (int tries = 0; tries < 8; ++tries) {
            if (mulk_compat_sock_poll1(c->fd, POLLIN, 1000, NULL) <= 0) break;
            ssize_t r = mulk_compat_sock_recv(c->fd, buf + got, sizeof(buf) - got, 0);
            if (r <= 0) break;
            got += (size_t)r;

            uint8_t op = 0;
            int fin = 0, masked = 0;
            uint8_t payload[1900];
            size_t plen = 0, consumed = 0;
            int rc = mulk_ws_unpack_raw_frame(buf, got, &op, &fin, &masked, payload, sizeof(payload), &plen, &consumed);
            if (rc == 1) {
                if (op == 0x9u) {
                    /* Automatic RFC 6455 Pong reply to Ping control frame */
                    c->ping_count++;
                    uint8_t pong[256];
                    uint32_t m = c->is_client ? 0x13572468u : 0u;
                    int plen_w = mulk_ws_pack_raw_frame(0xAu, 1, m, payload, plen, pong, sizeof(pong));
                    if (plen_w > 0) (void)mulk_compat_sock_send(c->fd, pong, (size_t)plen_w, 0);
                    got = 0;
                    continue;
                }
                if (op == 0xAu) {
                    c->pong_count++;
                    snprintf(out, 4096u, "pong:%s", (const char*)payload);
                    return out;
                }
                if (op == 0x8u) {
                    c->is_open = 0;
                    if (plen >= 2u) {
                        c->close_code = (int64_t)(((uint16_t)payload[0] << 8) | (uint16_t)payload[1]);
                    }
                    return out;
                }
                snprintf(out, 4096u, "%s", (const char*)payload);
                return out;
            }
            if (rc < 0) break;
        }
        return out;
    }

    if (c->q_count == 0) return out;
    snprintf(out, 4096u, "%s", c->queue[c->q_head]);
    c->q_head = (c->q_head + 1u) % MULK_WS_Q_CAP;
    c->q_count--;
    return out;
}

MULK_WSSSE_UNUSED static inline int64_t mulk_ws_ping(int64_t ch, const char* nonce) {
    if (ch < 0 || ch >= MULK_WS_MAX_CHANNELS) return -1;
    MulkWsChannel* c = &mulk_ws_channels[ch];
    if (!c->in_use || !c->is_open) return -1;
    const char* n = nonce ? nonce : "hb";
    c->ping_count++;
    if (c->fd >= 0) {
        uint8_t frame[256];
        uint32_t m = c->is_client ? 0xCAFEBABEu : 0u;
        int wlen = mulk_ws_pack_raw_frame(0x9u, 1, m, (const uint8_t*)n, strlen(n), frame, sizeof(frame));
        if (wlen < 0) return -1;
        if (mulk_compat_sock_send(c->fd, frame, (size_t)wlen, 0) <= 0) return -1;
        return c->ping_count;
    }
    c->pong_count++;
    return c->pong_count;
}

MULK_WSSSE_UNUSED static inline int64_t mulk_ws_pong_count(int64_t ch) {
    if (ch < 0 || ch >= MULK_WS_MAX_CHANNELS || !mulk_ws_channels[ch].in_use) return -1;
    return mulk_ws_channels[ch].pong_count;
}

MULK_WSSSE_UNUSED static inline int64_t mulk_ws_close(int64_t ch, int64_t code) {
    if (ch < 0 || ch >= MULK_WS_MAX_CHANNELS || !mulk_ws_channels[ch].in_use) return -1;
    MulkWsChannel* c = &mulk_ws_channels[ch];
    c->close_code = code;
    if (c->fd >= 0) {
        if (c->is_open) {
            uint8_t payload[2] = {
                (uint8_t)(((uint16_t)code >> 8) & 0xFFu),
                (uint8_t)((uint16_t)code & 0xFFu)
            };
            uint8_t frame[16];
            uint32_t m = c->is_client ? 0xDEADBEEFu : 0u;
            int wlen = mulk_ws_pack_raw_frame(0x8u, 1, m, payload, 2u, frame, sizeof(frame));
            if (wlen > 0) (void)mulk_compat_sock_send(c->fd, frame, (size_t)wlen, 0);
        }
        mulk_compat_sock_close(c->fd);
        c->fd = -1;
    }
    c->is_open = 0;
    c->in_use = 0;
    return code;
}

MULK_WSSSE_UNUSED static inline int64_t mulk_ws_listen_local(int64_t port) {
    int fd = mulk_compat_sock_socket(AF_INET, SOCK_STREAM, 0);
    if (fd < 0) return -1;
    int yes = 1;
    (void)mulk_compat_sock_setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &yes, sizeof(yes));
    struct sockaddr_in addr;
    memset(&addr, 0, sizeof(addr));
    addr.sin_family = AF_INET;
    const char* host = getenv("MULK_HTTP_HOST");
    if (host && (strcmp(host, "0.0.0.0") == 0 || strcmp(host, "*") == 0)) {
        addr.sin_addr.s_addr = htonl(INADDR_ANY);
    } else if (host && host[0]) {
        uint32_t parsed = (uint32_t)inet_addr(host);
        addr.sin_addr.s_addr = (parsed != (uint32_t)INADDR_NONE) ? parsed : htonl(INADDR_LOOPBACK);
    } else {
        addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    }
    addr.sin_port = htons((uint16_t)port);
    if (bind(fd, (struct sockaddr*)&addr, sizeof(addr)) != 0 || listen(fd, 128) != 0) {
        mulk_compat_sock_close(fd);
        return -1;
    }
    return (int64_t)fd;
}

MULK_WSSSE_UNUSED static inline int64_t mulk_ws_bound_port(int64_t listen_fd) {
    if (listen_fd < 0) return -1;
    struct sockaddr_in addr;
    socklen_t len = sizeof(addr);
    if (getsockname((int)listen_fd, (struct sockaddr*)&addr, &len) != 0) return -1;
    return (int64_t)ntohs(addr.sin_port);
}

MULK_WSSSE_UNUSED static inline int64_t mulk_ws_accept_client(int64_t listen_fd, int64_t timeout_ms) {
    if (listen_fd < 0) return -1;
    if (mulk_compat_sock_poll1((int)listen_fd, POLLIN, (int)timeout_ms, NULL) <= 0) return -1;
    int cli = mulk_compat_sock_accept((int)listen_fd, NULL, NULL);
    if (cli < 0) return -1;

    char req[1024];
    ssize_t rn = mulk_compat_sock_recv(cli, req, sizeof(req) - 1u, 0);
    if (rn <= 0) {
        mulk_compat_sock_close(cli);
        return -1;
    }
    req[rn] = '\0';
    const char* resp = mulk_ws_handshake_response(req);
    (void)mulk_compat_sock_send(cli, resp, strlen(resp), 0);
    if (strstr(resp, "101 ") == NULL) {
        mulk_compat_sock_close(cli);
        return -1;
    }
    int64_t ch = mulk_ws_alloc_channel("/ws", cli, 0);
    if (ch < 0) mulk_compat_sock_close(cli);
    return ch;
}

MULK_WSSSE_UNUSED static inline int64_t mulk_ws_connect_local(
    int64_t port, const char* path, const char* client_key
) {
    int fd = mulk_compat_sock_socket(AF_INET, SOCK_STREAM, 0);
    if (fd < 0) return -1;
    struct sockaddr_in addr;
    memset(&addr, 0, sizeof(addr));
    addr.sin_family = AF_INET;
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    addr.sin_port = htons((uint16_t)port);
    if (connect(fd, (struct sockaddr*)&addr, sizeof(addr)) != 0) {
        mulk_compat_sock_close(fd);
        return -1;
    }
    const char* key = (client_key && client_key[0]) ? client_key : "dGhlIHNhbXBsZSBub25jZQ==";
    const char* p = (path && path[0]) ? path : "/ws";
    char req[512];
    int rn = snprintf(
        req, sizeof(req),
        "GET %s HTTP/1.1\r\n"
        "Host: 127.0.0.1\r\n"
        "Upgrade: websocket\r\n"
        "Connection: Upgrade\r\n"
        "Sec-WebSocket-Key: %s\r\n"
        "Sec-WebSocket-Version: 13\r\n"
        "\r\n",
        p, key
    );
    if (rn <= 0 || mulk_compat_sock_send(fd, req, (size_t)rn, 0) <= 0) {
        mulk_compat_sock_close(fd);
        return -1;
    }
    char resp[1024];
    if (mulk_compat_sock_poll1(fd, POLLIN, 1000, NULL) <= 0) {
        mulk_compat_sock_close(fd);
        return -1;
    }
    ssize_t n = mulk_compat_sock_recv(fd, resp, sizeof(resp) - 1u, 0);
    if (n <= 0) {
        mulk_compat_sock_close(fd);
        return -1;
    }
    resp[n] = '\0';
    if (!mulk_ws_verify_handshake_resp(key, resp)) {
        mulk_compat_sock_close(fd);
        return -1;
    }
    int64_t ch = mulk_ws_alloc_channel(p, fd, 1);
    if (ch < 0) mulk_compat_sock_close(fd);
    return ch;
}

MULK_WSSSE_UNUSED static inline void mulk_ws_close_listener(int64_t listen_fd) {
    if (listen_fd >= 0) mulk_compat_sock_close((int)listen_fd);
}

/* ============================================================================
 * 4. Native Server-Sent Events (`SSE` / `text/event-stream` + `Last-Event-ID`)
 * ============================================================================ */

enum { MULK_SSE_MAX_STREAMS = 8, MULK_SSE_RING_CAP = 32 };

typedef struct {
    int64_t id;
    int64_t retry_ms;
    char event_name[64];
    char data[384];
} MulkSseEvent;

typedef struct {
    int in_use;
    char topic[128];
    int64_t next_id;
    MulkSseEvent ring[MULK_SSE_RING_CAP];
} MulkSseStream;

MULK_WSSSE_UNUSED static MulkSseStream mulk_sse_streams[MULK_SSE_MAX_STREAMS];

static inline void mulk_sse_sanitize_line(const char* src, char* dst, size_t cap) {
    if (!dst || cap == 0) return;
    size_t pos = 0;
    if (src) {
        for (size_t i = 0; src[i] && pos + 1u < cap; ++i) {
            if (src[i] == '\r' || src[i] == '\n') continue;
            dst[pos++] = src[i];
        }
    }
    dst[pos] = '\0';
}

MULK_WSSSE_UNUSED static inline const char* mulk_sse_response_headers(const char* cors_origin) {
    char* out = mulk_ws_next_slot();
    const char* origin = (cors_origin && cors_origin[0]) ? cors_origin : "";
    if (origin[0]) {
        snprintf(
            out, 4096u,
            "HTTP/1.1 200 OK\r\n"
            "Content-Type: text/event-stream; charset=utf-8\r\n"
            "Cache-Control: no-cache, no-transform\r\n"
            "Connection: keep-alive\r\n"
            "X-Accel-Buffering: no\r\n"
            "X-Content-Type-Options: nosniff\r\n"
            "Access-Control-Allow-Origin: %s\r\n"
            "\r\n",
            origin
        );
    } else {
        snprintf(
            out, 4096u,
            "HTTP/1.1 200 OK\r\n"
            "Content-Type: text/event-stream; charset=utf-8\r\n"
            "Cache-Control: no-cache, no-transform\r\n"
            "Connection: keep-alive\r\n"
            "X-Accel-Buffering: no\r\n"
            "X-Content-Type-Options: nosniff\r\n"
            "\r\n"
        );
    }
    return out;
}

static inline size_t mulk_sse_append_event_to(
    char* dst, size_t dst_cap, size_t pos,
    int64_t id, const char* event_name, const char* data, int64_t retry_ms
) {
    if (id > 0 && pos < dst_cap) {
        int n = snprintf(dst + pos, dst_cap - pos, "id: %lld\n", (long long)id);
        if (n > 0) pos += ((size_t)n < dst_cap - pos) ? (size_t)n : (dst_cap - pos - 1u);
    }
    if (event_name && event_name[0] && pos < dst_cap) {
        char clean_ev[64];
        mulk_sse_sanitize_line(event_name, clean_ev, sizeof(clean_ev));
        if (clean_ev[0]) {
            int n = snprintf(dst + pos, dst_cap - pos, "event: %s\n", clean_ev);
            if (n > 0) pos += ((size_t)n < dst_cap - pos) ? (size_t)n : (dst_cap - pos - 1u);
        }
    }
    if (retry_ms > 0 && pos < dst_cap) {
        int n = snprintf(dst + pos, dst_cap - pos, "retry: %lld\n", (long long)retry_ms);
        if (n > 0) pos += ((size_t)n < dst_cap - pos) ? (size_t)n : (dst_cap - pos - 1u);
    }
    const char* d = data ? data : "";
    const char* cur = d;
    while (pos + 8u < dst_cap) {
        const char* nl = strchr(cur, '\n');
        size_t seg_len = nl ? (size_t)(nl - cur) : strlen(cur);
        if (seg_len > 0 && cur[seg_len - 1u] == '\r') seg_len--;
        int n = snprintf(dst + pos, dst_cap - pos, "data: %.*s\n", (int)seg_len, cur);
        if (n > 0) pos += ((size_t)n < dst_cap - pos) ? (size_t)n : (dst_cap - pos - 1u);
        if (!nl) break;
        cur = nl + 1;
    }
    if (pos + 1u < dst_cap) {
        dst[pos++] = '\n';
        dst[pos] = '\0';
    }
    return pos;
}

MULK_WSSSE_UNUSED static inline const char* mulk_sse_format_event(
    int64_t id, const char* event_name, const char* data, int64_t retry_ms
) {
    char* out = mulk_ws_next_slot();
    mulk_sse_append_event_to(out, 4096u, 0u, id, event_name, data, retry_ms);
    return out;
}

MULK_WSSSE_UNUSED static inline int64_t mulk_sse_stream_open(const char* topic) {
    for (int i = 0; i < MULK_SSE_MAX_STREAMS; ++i) {
        if (!mulk_sse_streams[i].in_use) {
            memset(&mulk_sse_streams[i], 0, sizeof(MulkSseStream));
            mulk_sse_streams[i].in_use = 1;
            mulk_sse_streams[i].next_id = 1;
            snprintf(mulk_sse_streams[i].topic, sizeof(mulk_sse_streams[i].topic), "%s", topic ? topic : "events");
            return (int64_t)i;
        }
    }
    return -1;
}

MULK_WSSSE_UNUSED static inline int64_t mulk_sse_publish(
    int64_t stream_id, const char* event_name, const char* data, int64_t retry_ms
) {
    if (stream_id < 0 || stream_id >= MULK_SSE_MAX_STREAMS || !mulk_sse_streams[stream_id].in_use) {
        return -1;
    }
    MulkSseStream* s = &mulk_sse_streams[stream_id];
    int64_t assigned = s->next_id++;
    size_t idx = (size_t)((assigned - 1) % MULK_SSE_RING_CAP);
    s->ring[idx].id = assigned;
    s->ring[idx].retry_ms = retry_ms;
    mulk_sse_sanitize_line(event_name ? event_name : "message", s->ring[idx].event_name, 64u);
    snprintf(s->ring[idx].data, sizeof(s->ring[idx].data), "%s", data ? data : "");
    return assigned;
}

MULK_WSSSE_UNUSED static inline int64_t mulk_sse_stream_count(int64_t stream_id) {
    if (stream_id < 0 || stream_id >= MULK_SSE_MAX_STREAMS || !mulk_sse_streams[stream_id].in_use) {
        return -1;
    }
    return mulk_sse_streams[stream_id].next_id - 1;
}

MULK_WSSSE_UNUSED static inline const char* mulk_sse_poll_since(
    int64_t stream_id, int64_t last_event_id
) {
    char* out = mulk_ws_next_slot();
    if (stream_id < 0 || stream_id >= MULK_SSE_MAX_STREAMS || !mulk_sse_streams[stream_id].in_use) {
        return out;
    }
    MulkSseStream* s = &mulk_sse_streams[stream_id];
    int64_t max_id = s->next_id - 1;
    if (max_id <= 0 || last_event_id >= max_id) return out;

    int64_t earliest = max_id - (int64_t)MULK_SSE_RING_CAP + 1;
    if (earliest < 1) earliest = 1;
    int64_t start_id = last_event_id + 1;
    if (start_id < earliest) start_id = earliest;

    size_t pos = 0;
    for (int64_t eid = start_id; eid <= max_id; ++eid) {
        size_t idx = (size_t)((eid - 1) % MULK_SSE_RING_CAP);
        if (s->ring[idx].id == eid) {
            pos = mulk_sse_append_event_to(
                out, 4096u, pos, eid,
                s->ring[idx].event_name, s->ring[idx].data, s->ring[idx].retry_ms
            );
        }
    }
    return out;
}

MULK_WSSSE_UNUSED static inline int64_t mulk_sse_serve_once(
    int64_t listen_fd, int64_t stream_id, int64_t timeout_ms
) {
    if (listen_fd < 0 || stream_id < 0 || stream_id >= MULK_SSE_MAX_STREAMS) return -1;
    if (mulk_compat_sock_poll1((int)listen_fd, POLLIN, (int)timeout_ms, NULL) <= 0) return 0;
    int cli = mulk_compat_sock_accept((int)listen_fd, NULL, NULL);
    if (cli < 0) return -1;
    char req[1024];
    ssize_t rn = mulk_compat_sock_recv(cli, req, sizeof(req) - 1u, 0);
    req[rn > 0 ? rn : 0] = '\0';

    char last_hdr[64];
    int64_t since_id = 0;
    if (mulk_ws_extract_header(req, "Last-Event-ID", last_hdr, sizeof(last_hdr))) {
        since_id = strtoll(last_hdr, NULL, 10);
    }
    const char* hdrs = mulk_sse_response_headers("");
    const char* body = mulk_sse_poll_since(stream_id, since_id);
    (void)mulk_compat_sock_send(cli, hdrs, strlen(hdrs), 0);
    if (body[0]) (void)mulk_compat_sock_send(cli, body, strlen(body), 0);
    mulk_compat_sock_close(cli);
    return 1;
}

MULK_WSSSE_UNUSED static inline const char* mulk_sse_fetch_local(
    int64_t port, const char* path, int64_t last_event_id
) {
    char* out = mulk_ws_next_slot();
    int fd = mulk_compat_sock_socket(AF_INET, SOCK_STREAM, 0);
    if (fd < 0) return out;
    struct sockaddr_in addr;
    memset(&addr, 0, sizeof(addr));
    addr.sin_family = AF_INET;
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    addr.sin_port = htons((uint16_t)port);
    if (connect(fd, (struct sockaddr*)&addr, sizeof(addr)) != 0) {
        mulk_compat_sock_close(fd);
        return out;
    }
    char req[512];
    int rn = 0;
    if (last_event_id > 0) {
        rn = snprintf(
            req, sizeof(req),
            "GET %s HTTP/1.1\r\nHost: 127.0.0.1\r\nAccept: text/event-stream\r\nLast-Event-ID: %lld\r\nConnection: close\r\n\r\n",
            path ? path : "/events", (long long)last_event_id
        );
    } else {
        rn = snprintf(
            req, sizeof(req),
            "GET %s HTTP/1.1\r\nHost: 127.0.0.1\r\nAccept: text/event-stream\r\nConnection: close\r\n\r\n",
            path ? path : "/events"
        );
    }
    if (rn > 0) (void)mulk_compat_sock_send(fd, req, (size_t)rn, 0);

    size_t total = 0;
    while (total + 1u < 4096u && mulk_compat_sock_poll1(fd, POLLIN, 500, NULL) > 0) {
        ssize_t r = mulk_compat_sock_recv(fd, out + total, 4096u - 1u - total, 0);
        if (r <= 0) break;
        total += (size_t)r;
    }
    out[total] = '\0';
    mulk_compat_sock_close(fd);
    const char* body = strstr(out, "\r\n\r\n");
    if (body) {
        size_t blen = strlen(body + 4);
        memmove(out, body + 4, blen + 1u);
    }
    return out;
}

MULK_WSSSE_UNUSED static inline int64_t mulk_sse_stream_close(int64_t stream_id) {
    if (stream_id < 0 || stream_id >= MULK_SSE_MAX_STREAMS || !mulk_sse_streams[stream_id].in_use) {
        return -1;
    }
    mulk_sse_streams[stream_id].in_use = 0;
    return 0;
}

#endif // MULK_WS_SSE_RT_H
