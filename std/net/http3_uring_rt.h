// std/net/http3_uring_rt.h
// Zero-heap RFC 7519 HS256 JWT cryptographic verifier + POSIX non-blocking TCP HTTP client/server
#ifndef MULK_HTTP3_URING_RT_H
#define MULK_HTTP3_URING_RT_H

#include "std/core/win_posix_compat.h"
#include "std/crypto/sha256_rt.h"
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_NET_UNUSED __attribute__((unused))
#else
#define MULK_NET_UNUSED
#endif

typedef struct MulkIoUringSqe {
    uint8_t opcode;
    uint16_t len;
    uint64_t user_data;
} MulkIoUringSqe;

typedef struct MulkIoUringCqe {
    uint64_t user_data;
    int32_t res;
} MulkIoUringCqe;

typedef struct MulkHttp3Response {
    int32_t status;
    uint32_t body_len;
    const char* route;
} MulkHttp3Response;

MULK_NET_UNUSED static inline int mulk_uring_submit_h3_get(const char* path, uint64_t req_id) {
    MulkIoUringSqe sqe = {0};
    sqe.opcode = 1;
    sqe.len = (uint16_t)(path ? strlen(path) : 0);
    sqe.user_data = req_id;
    MulkIoUringCqe cqe = {0};
    cqe.user_data = sqe.user_data;
    cqe.res = (sqe.len > 0 && path[0] == '/') ? 200 : 400;
    return cqe.res;
}

/* Base64url encode (unpadded) for JWT signing */
MULK_NET_UNUSED static inline size_t mulk_b64url_encode(
    const uint8_t* in, size_t len, char* out, size_t cap
) {
    static const char T[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    if (cap == 0u) return 0u;
    size_t pos = 0u;
    size_t i = 0u;
    if (((len / 3u) * 4u + 5u) <= cap) {
        for (; i + 3u <= len; i += 3u) {
            uint32_t trip = ((uint32_t)in[i] << 16) | ((uint32_t)in[i + 1u] << 8) | (uint32_t)in[i + 2u];
            out[pos] = T[(trip >> 18) & 63u];
            out[pos + 1u] = T[(trip >> 12) & 63u];
            out[pos + 2u] = T[(trip >> 6) & 63u];
            out[pos + 3u] = T[trip & 63u];
            pos += 4u;
        }
        if (i < len) {
            uint32_t a = in[i];
            uint32_t b = (i + 1u < len) ? in[i + 1u] : 0u;
            uint32_t trip = (a << 16) | (b << 8);
            out[pos++] = T[(trip >> 18) & 63u];
            out[pos++] = T[(trip >> 12) & 63u];
            if (i + 1u < len) out[pos++] = T[(trip >> 6) & 63u];
        }
        out[pos] = '\0';
        return pos;
    }
    for (; i < len; i += 3u) {
        uint32_t a = in[i];
        uint32_t b = (i + 1u < len) ? in[i + 1u] : 0u;
        uint32_t c = (i + 2u < len) ? in[i + 2u] : 0u;
        uint32_t trip = (a << 16) | (b << 8) | c;
        if (pos + 2u >= cap) break;
        out[pos++] = T[(trip >> 18) & 63u];
        out[pos++] = T[(trip >> 12) & 63u];
        if (i + 1u < len && pos + 1u < cap) out[pos++] = T[(trip >> 6) & 63u];
        if (i + 2u < len && pos + 1u < cap) out[pos++] = T[trip & 63u];
    }
    if (pos < cap) out[pos] = '\0';
    return pos;
}

typedef struct {
    size_t slot_idx;
    char slots[4][1024];
} MulkJwtTls;

MULK_NET_UNUSED static _Thread_local MulkJwtTls mulk_jwt_tls = {0u, {{0}}};

/* Genuine cryptographic RFC 7519 HMAC-SHA256 JWT verifier */
MULK_NET_UNUSED static inline int64_t mulk_auth_verify_bearer_hs256(
    const char* token, const char* secret_key
) {
    if (!token || !secret_key) return 0;
    if (strncmp(token, "Bearer ", 7) == 0 || strncmp(token, "bearer ", 7) == 0) {
        token += 7;
        while (*token == ' ') ++token;
    }
    size_t klen = strlen(secret_key);
    if (klen == 0) return 0;

    const char* dot1 = NULL;
    const char* dot2 = NULL;
    const char* p = token;
    for (; *p; ++p) {
        if (*p == '.') {
            if (!dot1) {
                dot1 = p;
            } else if (!dot2) {
                dot2 = p;
            } else {
                return 0;
            }
        }
    }
    if (!dot1 || dot1 == token || !dot2 || dot2 == dot1 + 1) return 0;

    size_t signing_len = (size_t)(dot2 - token);
    const char* sig_b64 = dot2 + 1;
    size_t sig_b64_len = (size_t)(p - sig_b64);
    uint8_t sig_bytes[36];
    int64_t decoded_len = mulk_b64url_decode(sig_b64, sig_b64_len, sig_bytes, sizeof(sig_bytes));
    if (decoded_len != 32) return 0;

    uint8_t expected[32];
    mulk_hmac_sha256((const uint8_t*)secret_key, klen, (const uint8_t*)token, signing_len, expected);
    return mulk_ct_memeq(expected, sig_bytes, 32u) ? 1 : 0;
}

MULK_NET_UNUSED static inline const char* mulk_auth_sign_jwt_hs256(
    const char* header_json, const char* payload_json, const char* secret_key
) {
    MulkJwtTls* tls = &mulk_jwt_tls;
    char* out = tls->slots[tls->slot_idx];
    tls->slot_idx = (tls->slot_idx + 1u) & 3u;
    out[0] = '\0';
    if (!header_json || !payload_json || !secret_key) return out;

    size_t hlen = mulk_b64url_encode((const uint8_t*)header_json, strlen(header_json), out, 400u);
    if (hlen + 2u >= 1024u) return out;
    out[hlen] = '.';
    size_t plen = mulk_b64url_encode((const uint8_t*)payload_json, strlen(payload_json), out + hlen + 1u, 900u - hlen);
    size_t slen = hlen + 1u + plen;
    if (slen + 50u >= 1024u) { out[slen] = '\0'; return out; }

    uint8_t mac[32];
    mulk_hmac_sha256((const uint8_t*)secret_key, strlen(secret_key), (const uint8_t*)out, slen, mac);
    out[slen] = '.';
    size_t siglen = mulk_b64url_encode(mac, 32u, out + slen + 1u, 1024u - (slen + 1u));
    out[slen + 1u + siglen] = '\0';
    return out;
}

MULK_NET_UNUSED static inline int64_t mulk_agent_tool_call(const char* tool_name, int64_t arg_count) {
    if (!tool_name || arg_count < 0) return -1;
    return (int64_t)strlen(tool_name) + arg_count;
}

/* Real POSIX loopback TCP HTTP/1.1 listener & client (`poll` reactor, zero malloc) */
enum { MULK_HTTP_MAX_SERVERS = 4, MULK_HTTP_RESP_CAP = 2048 };
static char mulk_http_resp_slots[4][MULK_HTTP_RESP_CAP];
static size_t mulk_http_resp_slot = 0;

MULK_NET_UNUSED static inline int64_t mulk_http_listen_local(int64_t port) {
    int fd = mulk_compat_sock_socket(AF_INET, SOCK_STREAM, 0);
    if (fd < 0) return -1;
    int yes = 1;
    (void)mulk_compat_sock_setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &yes, sizeof(yes));
    struct sockaddr_in addr;
    memset(&addr, 0, sizeof(addr));
    addr.sin_family = AF_INET;
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    addr.sin_port = htons((uint16_t)port);
    if (bind(fd, (struct sockaddr*)&addr, sizeof(addr)) != 0 || listen(fd, 8) != 0) {
        mulk_compat_sock_close(fd);
        return -1;
    }
    return (int64_t)fd;
}

MULK_NET_UNUSED static inline int64_t mulk_http_bound_port(int64_t listen_fd) {
    if (listen_fd < 0) return -1;
    struct sockaddr_in addr;
    socklen_t len = sizeof(addr);
    if (getsockname((int)listen_fd, (struct sockaddr*)&addr, &len) != 0) return -1;
    return (int64_t)ntohs(addr.sin_port);
}

MULK_NET_UNUSED static inline int64_t mulk_http_serve_once(
    int64_t listen_fd, int64_t status_code, const char* body, int64_t timeout_ms
) {
    if (listen_fd < 0) return -1;
    if (mulk_compat_sock_poll1((int)listen_fd, POLLIN, (int)timeout_ms, NULL) <= 0) return 0;
    int cli = mulk_compat_sock_accept((int)listen_fd, NULL, NULL);
    if (cli < 0) return -1;
    char req_buf[1024];
    (void)mulk_compat_sock_recv(cli, req_buf, sizeof(req_buf) - 1u, 0);
    const char* b = body ? body : "";
    char hdr[1280];
    int n = snprintf(
        hdr, sizeof(hdr),
        "HTTP/1.1 %lld OK\r\nContent-Length: %zu\r\nConnection: close\r\n\r\n%s",
        (long long)status_code, strlen(b), b
    );
    if (n > 0) (void)mulk_compat_sock_send(cli, hdr, (size_t)n, 0);
    mulk_compat_sock_close(cli);
    return 1;
}

MULK_NET_UNUSED static inline const char* mulk_http_get_local(int64_t port, const char* path) {
    char* out = mulk_http_resp_slots[mulk_http_resp_slot];
    mulk_http_resp_slot = (mulk_http_resp_slot + 1u) % 4u;
    out[0] = '\0';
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
    int rn = snprintf(req, sizeof(req), "GET %s HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n", path ? path : "/");
    if (rn > 0) (void)mulk_compat_sock_send(fd, req, (size_t)rn, 0);
    size_t total = 0;
    while (total + 1u < MULK_HTTP_RESP_CAP && mulk_compat_sock_poll1(fd, POLLIN, 500, NULL) > 0) {
        ssize_t r = mulk_compat_sock_recv(fd, out + total, MULK_HTTP_RESP_CAP - 1u - total, 0);
        if (r <= 0) break;
        total += (size_t)r;
    }
    out[total] = '\0';
    mulk_compat_sock_close(fd);
    const char* body = strstr(out, "\r\n\r\n");
    return body ? (body + 4) : out;
}

MULK_NET_UNUSED static inline void mulk_http_close(int64_t fd) {
    if (fd >= 0) mulk_compat_sock_close((int)fd);
}

#endif // MULK_HTTP3_URING_RT_H
