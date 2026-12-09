// std/net/http_client_rt.h
// Shared POSIX HTTP/1.1 + Native TLS 1.3 Client & Full AWS SigV4 Canonical Request Signer
#ifndef MULK_HTTP_CLIENT_RT_H
#define MULK_HTTP_CLIENT_RT_H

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
#include "std/net/tls_rt.h"
#include <ctype.h>
#include <errno.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#if defined(_WIN32)
#if !defined(_WIN32_WINNT) || (_WIN32_WINNT < 0x0600)
#undef _WIN32_WINNT
#define _WIN32_WINNT 0x0601
#endif
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <winsock2.h>
#include <ws2tcpip.h>
#if defined(__MINGW32__) || defined(__MINGW64__)
#include <sys/types.h>
#elif !defined(MULK_SSIZE_T_DEFINED)
#define MULK_SSIZE_T_DEFINED 1
typedef intptr_t mulk_ssize_t;
#ifndef ssize_t
#define ssize_t mulk_ssize_t
#endif
#endif
static inline void mulk_hc_wsa_once(void) {
    static int inited = 0;
    if (!inited) {
        WSADATA wsa;
        (void)WSAStartup(MAKEWORD(2, 2), &wsa);
        inited = 1;
    }
}
static inline int mulk_sock_close_fd(int s) { return closesocket((SOCKET)(uintptr_t)s); }
static inline ssize_t mulk_sock_send_raw(int s, const void* p, size_t n) { return (ssize_t)send((SOCKET)(uintptr_t)s, (const char*)p, (int)n, 0); }
static inline ssize_t mulk_sock_recv_raw(int s, void* p, size_t n) { return (ssize_t)recv((SOCKET)(uintptr_t)s, (char*)p, (int)n, 0); }
#else
#include <arpa/inet.h>
#include <fcntl.h>
#include <netdb.h>
#include <poll.h>
#include <sys/socket.h>
#include <unistd.h>
static inline int mulk_sock_close_fd(int s) { return close(s); }
static inline ssize_t mulk_sock_send_raw(int s, const void* p, size_t n) { return send(s, p, n, 0); }
static inline ssize_t mulk_sock_recv_raw(int s, void* p, size_t n) { return recv(s, p, n, 0); }
#endif

#if defined(__GNUC__) || defined(__clang__)
#define MULK_HC_UNUSED __attribute__((unused))
#else
#define MULK_HC_UNUSED
#endif

MULK_HC_UNUSED static inline int mulk_http_parse_url(
    const char* url, int* out_tls, char* host, size_t host_cap,
    int* out_port, char* path, size_t path_cap
) {
    if (!url || !host || host_cap == 0u || !path || path_cap == 0u) return -1;
    *out_tls = 0;
    *out_port = 80;
    host[0] = '\0';
    snprintf(path, path_cap, "/");

    const char* rest = url;
    if (strncmp(url, "https://", 8) == 0) {
        *out_tls = 1;
        *out_port = 443;
        rest = url + 8;
    } else if (strncmp(url, "http://", 7) == 0) {
        rest = url + 7;
    } else {
        return -1;
    }

    const char* slash = strchr(rest, '/');
    const char* qmark = strchr(rest, '?');
    const char* host_end = rest + strlen(rest);
    if (slash && slash < host_end) host_end = slash;
    if (qmark && qmark < host_end) host_end = qmark;

    size_t hspan = (size_t)(host_end - rest);
    if (hspan == 0u || hspan >= host_cap) return -1;
    const char* colon = (const char*)memchr(rest, ':', hspan);
    if (colon) {
        size_t hl = (size_t)(colon - rest);
        if (hl == 0u || hl >= host_cap) return -1;
        memcpy(host, rest, hl);
        host[hl] = '\0';
        int p = atoi(colon + 1);
        if (p <= 0 || p > 65535) return -1;
        *out_port = p;
    } else {
        memcpy(host, rest, hspan);
        host[hspan] = '\0';
    }
    if (slash) {
        snprintf(path, path_cap, "%s", slash);
    } else if (qmark) {
        snprintf(path, path_cap, "/%s", qmark);
    }
    return 0;
}

MULK_HC_UNUSED static inline int mulk_http_tcp_connect(const char* host, int port, int timeout_ms) {
    if (!host || !host[0] || port <= 0) return -1;
    if (timeout_ms <= 0) timeout_ms = 2000;
#if defined(_WIN32)
    mulk_hc_wsa_once();
#endif

    struct sockaddr_in direct_v4;
    struct addrinfo direct_ai;
    struct addrinfo* res = NULL;
    bool used_gai = false;
    memset(&direct_v4, 0, sizeof(direct_v4));
    memset(&direct_ai, 0, sizeof(direct_ai));
    if (inet_pton(AF_INET, host, &direct_v4.sin_addr) == 1) {
        direct_v4.sin_family = AF_INET;
        direct_v4.sin_port = htons((uint16_t)port);
        direct_ai.ai_family = AF_INET;
        direct_ai.ai_socktype = SOCK_STREAM;
        direct_ai.ai_addr = (struct sockaddr*)&direct_v4;
        direct_ai.ai_addrlen = sizeof(direct_v4);
        res = &direct_ai;
    } else {
        char ps[16];
        snprintf(ps, sizeof(ps), "%d", port);
        struct addrinfo hints;
        memset(&hints, 0, sizeof(hints));
        hints.ai_family = AF_UNSPEC;
        hints.ai_socktype = SOCK_STREAM;
        if (getaddrinfo(host, ps, &hints, &res) != 0 || !res) return -1;
        used_gai = true;
    }

    int fd = -1;
    for (struct addrinfo* it = res; it; it = it->ai_next) {
#if defined(_WIN32)
        SOCKET ws = socket(it->ai_family, it->ai_socktype, it->ai_protocol);
        if (ws == INVALID_SOCKET) continue;
        u_long nb = 1;
        (void)ioctlsocket(ws, FIONBIO, &nb);
        int rc = connect(ws, it->ai_addr, (int)it->ai_addrlen);
        if (rc == 0 || WSAGetLastError() == WSAEWOULDBLOCK) {
            WSAPOLLFD pfd = { ws, POLLWRNORM, 0 };
            int pr = WSAPoll(&pfd, 1, timeout_ms);
            if (pr > 0) {
                int so_err = 0;
                int slen = (int)sizeof(so_err);
                if (getsockopt(ws, SOL_SOCKET, SO_ERROR, (char*)&so_err, &slen) == 0 && so_err == 0) {
                    nb = 0;
                    (void)ioctlsocket(ws, FIONBIO, &nb);
                    DWORD rto = (DWORD)timeout_ms;
                    (void)setsockopt(ws, SOL_SOCKET, SO_RCVTIMEO, (const char*)&rto, sizeof(rto));
                    (void)setsockopt(ws, SOL_SOCKET, SO_SNDTIMEO, (const char*)&rto, sizeof(rto));
                    fd = (int)ws;
                    break;
                }
            }
        }
        closesocket(ws);
#else
        int s = socket(it->ai_family, it->ai_socktype, it->ai_protocol);
        if (s < 0) continue;
#ifdef SO_NOSIGPIPE
        int yes = 1;
        (void)setsockopt(s, SOL_SOCKET, SO_NOSIGPIPE, &yes, sizeof(yes));
#endif
        int flags = fcntl(s, F_GETFL, 0);
        if (flags >= 0) (void)fcntl(s, F_SETFL, flags | O_NONBLOCK);
        int rc = connect(s, it->ai_addr, it->ai_addrlen);
        if (rc == 0 || (rc < 0 && errno == EINPROGRESS)) {
            struct pollfd pfd = { s, POLLOUT, 0 };
            int pr;
            do { pr = poll(&pfd, 1, timeout_ms); } while (pr < 0 && errno == EINTR);
            if (pr > 0) {
                int so_err = 0;
                socklen_t slen = sizeof(so_err);
                if (getsockopt(s, SOL_SOCKET, SO_ERROR, &so_err, &slen) == 0 && so_err == 0) {
                    if (flags >= 0) (void)fcntl(s, F_SETFL, flags);
                    struct timeval tv;
                    tv.tv_sec = timeout_ms / 1000;
                    tv.tv_usec = (suseconds_t)((timeout_ms % 1000) * 1000);
                    (void)setsockopt(s, SOL_SOCKET, SO_RCVTIMEO, &tv, sizeof(tv));
                    (void)setsockopt(s, SOL_SOCKET, SO_SNDTIMEO, &tv, sizeof(tv));
                    fd = s;
                    break;
                }
            }
        }
        close(s);
#endif
    }
    if (used_gai && res) freeaddrinfo(res);
    return fd;
}

static inline int mulk_http_ci_find_header(const char* hdrs, const char* key, char* val, size_t cap) {
    if (!hdrs || !key || !val || cap == 0u) return 0;
    val[0] = '\0';
    size_t klen = strlen(key);
    const char* line = hdrs;
    while (line && *line) {
        const char* nl = strstr(line, "\r\n");
        size_t llen = nl ? (size_t)(nl - line) : strlen(line);
        if (llen == 0u) break;
        if (llen > klen + 1u && line[klen] == ':') {
            int eq = 1;
            for (size_t i = 0; i < klen; ++i) {
                if (tolower((unsigned char)line[i]) != tolower((unsigned char)key[i])) {
                    eq = 0;
                    break;
                }
            }
            if (eq) {
                const char* p = line + klen + 1u;
                const char* end = line + llen;
                while (p < end && (*p == ' ' || *p == '\t')) p++;
                size_t vlen = (size_t)(end - p);
                if (vlen >= cap) vlen = cap - 1u;
                memcpy(val, p, vlen);
                val[vlen] = '\0';
                return 1;
            }
        }
        if (!nl) break;
        line = nl + 2;
    }
    return 0;
}

static inline size_t mulk_http_decode_chunked_dyn(
    const char* src, size_t src_len, char** io_dst, size_t* io_cap
) {
    if (!*io_dst || *io_cap == 0u) {
        *io_cap = (src_len > 0u ? src_len + 1u : 64u);
        *io_dst = (char*)malloc(*io_cap);
        if (!*io_dst) { *io_cap = 0u; return 0u; }
    }
    size_t pos = 0, w = 0;
    while (pos < src_len) {
        size_t chunk_sz = 0;
        int any = 0;
        while (pos < src_len) {
            char ch = src[pos];
            if (ch == '\r' || ch == ';') break;
            int d = -1;
            if (ch >= '0' && ch <= '9') d = ch - '0';
            else if (ch >= 'a' && ch <= 'f') d = ch - 'a' + 10;
            else if (ch >= 'A' && ch <= 'F') d = ch - 'A' + 10;
            else break;
            chunk_sz = (chunk_sz << 4) | (size_t)d;
            any = 1;
            pos++;
        }
        if (!any) break;
        while (pos < src_len && src[pos] != '\n') pos++;
        if (pos < src_len && src[pos] == '\n') pos++;
        if (chunk_sz == 0u) break;
        size_t avail = (pos < src_len) ? (src_len - pos) : 0u;
        size_t take = chunk_sz < avail ? chunk_sz : avail;
        if (w + take + 1u > *io_cap) {
            size_t nc = *io_cap;
            while (nc < w + take + 1u) nc *= 2u;
            char* nb = (char*)realloc(*io_dst, nc);
            if (!nb) break;
            *io_dst = nb;
            *io_cap = nc;
        }
        if (take > 0u) {
            memcpy(*io_dst + w, src + pos, take);
            w += take;
        }
        pos += take;
        if (pos + 2u <= src_len && src[pos] == '\r' && src[pos + 1u] == '\n') pos += 2u;
    }
    (*io_dst)[w] = '\0';
    return w;
}

static inline size_t mulk_http_decode_chunked(const char* src, size_t src_len, char* dst, size_t cap) {
    char* tmp = NULL;
    size_t tcap = 0;
    size_t got = mulk_http_decode_chunked_dyn(src, src_len, &tmp, &tcap);
    if (dst && cap > 0u) {
        size_t cpy = (got < cap - 1u) ? got : (cap - 1u);
        if (tmp && cpy > 0u) memcpy(dst, tmp, cpy);
        dst[cpy] = '\0';
    }
    free(tmp);
    return got < cap ? got : (cap > 0u ? cap - 1u : 0u);
}

static inline int mulk_http_request_dyn(
    const char* method, const char* url, const char* extra_headers,
    const void* body, size_t body_len, int timeout_ms,
    int* out_status, char** io_body, size_t* io_cap
) {
    if (out_status) *out_status = 0;
    if (io_body && *io_body && io_cap && *io_cap > 0u) (*io_body)[0] = '\0';
    if (!method || !url) return -1;

    int is_tls = 0, port = 80;
    char host[256], path[1024];
    if (mulk_http_parse_url(url, &is_tls, host, sizeof(host), &port, path, sizeof(path)) != 0) {
        return -1;
    }
    int fd = mulk_http_tcp_connect(host, port, timeout_ms > 0 ? timeout_ms : 2500);
    if (fd < 0) return -1;

    MulkTlsCtx* tctx = NULL;
    MulkTlsConn* tconn = NULL;
    if (is_tls) {
        int verify = 1;
        const char* env_insec = getenv("MULK_TLS_INSECURE");
        if (env_insec && strcmp(env_insec, "1") == 0) verify = 0;
        const char* ca = getenv("MULK_TLS_CA");
        tctx = mulk_tls_client_ctx_new(verify, (ca && ca[0]) ? ca : NULL, "\x08http/1.1", 9u);
        tconn = tctx ? mulk_tls_connect_fd(tctx, fd, host) : NULL;
        if (!tconn) {
            if (tctx) mulk_tls_ctx_free(tctx);
            mulk_sock_close_fd(fd);
            return -1;
        }
    }

    char host_hdr[300];
    if ((is_tls && port == 443) || (!is_tls && port == 80)) {
        snprintf(host_hdr, sizeof(host_hdr), "%s", host);
    } else {
        snprintf(host_hdr, sizeof(host_hdr), "%s:%d", host, port);
    }

    size_t hdr_cap = 2048u + (extra_headers ? strlen(extra_headers) : 0u);
    size_t req_cap = hdr_cap + body_len + 64u;
    char* req_buf = (char*)malloc(req_cap);
    if (!req_buf) {
        if (tconn) mulk_tls_close_conn(tconn);
        if (tctx) mulk_tls_ctx_free(tctx);
        mulk_sock_close_fd(fd);
        return -1;
    }

    int hn;
    if (body && body_len > 0u) {
        hn = snprintf(
            req_buf, hdr_cap,
            "%s %s HTTP/1.1\r\n"
            "Host: %s\r\n"
            "User-Agent: mulk/0.4\r\n"
            "Connection: close\r\n"
            "Content-Length: %zu\r\n"
            "%s"
            "\r\n",
            method, path, host_hdr, body_len, extra_headers ? extra_headers : ""
        );
    } else {
        hn = snprintf(
            req_buf, hdr_cap,
            "%s %s HTTP/1.1\r\n"
            "Host: %s\r\n"
            "User-Agent: mulk/0.4\r\n"
            "Connection: close\r\n"
            "%s"
            "\r\n",
            method, path, host_hdr, extra_headers ? extra_headers : ""
        );
    }
    if (hn <= 0 || (size_t)hn >= hdr_cap) {
        free(req_buf);
        if (tconn) mulk_tls_close_conn(tconn);
        if (tctx) mulk_tls_ctx_free(tctx);
        mulk_sock_close_fd(fd);
        return -1;
    }
    size_t total_send = (size_t)hn;
    if (body && body_len > 0u) {
        memcpy(req_buf + total_send, body, body_len);
        total_send += body_len;
    }

    ssize_t sent = 0;
    if (tconn) {
        sent = mulk_tls_write_all_conn(tconn, req_buf, total_send);
    } else {
        size_t off = 0;
        while (off < total_send) {
            ssize_t w = mulk_sock_send_raw(fd, req_buf + off, total_send - off);
            if (w <= 0) { sent = -1; break; }
            off += (size_t)w;
        }
        if (off == total_send) sent = (ssize_t)off;
    }
    free(req_buf);
    if (sent < 0) {
        if (tconn) mulk_tls_close_conn(tconn);
        if (tctx) mulk_tls_ctx_free(tctx);
        mulk_sock_close_fd(fd);
        return -1;
    }

    size_t max_body = 64u * 1024u * 1024u;
    size_t raw_cap = 16384u;
    char* raw = (char*)malloc(raw_cap);
    if (!raw) {
        if (tconn) mulk_tls_close_conn(tconn);
        if (tctx) mulk_tls_ctx_free(tctx);
        mulk_sock_close_fd(fd);
        return -1;
    }
    size_t got = 0;
    for (;;) {
        if (got + 4096u >= raw_cap) {
            if (raw_cap >= max_body) break;
            size_t ncap = raw_cap * 2u;
            if (ncap > max_body) ncap = max_body;
            char* nb = (char*)realloc(raw, ncap);
            if (!nb) break;
            raw = nb;
            raw_cap = ncap;
        }
        ssize_t n = tconn
            ? mulk_tls_read_conn(tconn, raw + got, raw_cap - 1u - got)
            : mulk_sock_recv_raw(fd, raw + got, raw_cap - 1u - got);
        if (n <= 0) break;
        got += (size_t)n;
    }
    raw[got] = '\0';

    if (tconn) mulk_tls_close_conn(tconn);
    if (tctx) mulk_tls_ctx_free(tctx);
    mulk_sock_close_fd(fd);

    if (got == 0u) {
        free(raw);
        return -1;
    }
    const char* sp = strchr(raw, ' ');
    if (!sp) {
        free(raw);
        return -1;
    }
    if (out_status) *out_status = atoi(sp + 1);
    const char* sep = strstr(raw, "\r\n\r\n");
    if (sep && io_body && io_cap) {
        size_t hdr_len = (size_t)(sep - raw) + 4u;
        const char* resp_body = raw + hdr_len;
        size_t resp_len = got - hdr_len;
        char hdr_tmp[4096];
        size_t hcopy = hdr_len < sizeof(hdr_tmp) - 1u ? hdr_len : sizeof(hdr_tmp) - 1u;
        memcpy(hdr_tmp, raw, hcopy);
        hdr_tmp[hcopy] = '\0';
        char te[64];
        if (mulk_http_ci_find_header(hdr_tmp, "Transfer-Encoding", te, sizeof(te)) &&
            (strstr(te, "chunked") != NULL || strstr(te, "CHUNKED") != NULL)) {
            (void)mulk_http_decode_chunked_dyn(resp_body, resp_len, io_body, io_cap);
        } else {
            if (!*io_body || *io_cap < resp_len + 1u) {
                size_t need = resp_len + 1u;
                size_t nc = (*io_cap >= 65536u) ? *io_cap : 65536u;
                while (nc < need) nc *= 2u;
                char* nb = (char*)realloc(*io_body, nc);
                if (nb) { *io_body = nb; *io_cap = nc; }
            }
            if (*io_body && *io_cap > 0u) {
                size_t copy = resp_len < (*io_cap - 1u) ? resp_len : (*io_cap - 1u);
                if (copy > 0u) memcpy(*io_body, resp_body, copy);
                (*io_body)[copy] = '\0';
            }
        }
    }
    free(raw);
    return 0;
}

/* Fixed-buffer signature kept compatible for in-stack / direct C callers */
MULK_HC_UNUSED static inline int mulk_http_request(
    const char* method, const char* url, const char* extra_headers,
    const void* body, size_t body_len, int timeout_ms,
    int* out_status, char* out_body, size_t out_cap
) {
    if (out_body && out_cap > 0u) out_body[0] = '\0';
    char* dyn = NULL;
    size_t dcap = 0;
    int rc = mulk_http_request_dyn(method, url, extra_headers, body, body_len, timeout_ms, out_status, &dyn, &dcap);
    if (rc == 0 && dyn && out_body && out_cap > 0u) {
        size_t len = strlen(dyn);
        if (len >= out_cap) len = out_cap - 1u;
        if (len > 0u) memcpy(out_body, dyn, len);
        out_body[len] = '\0';
    }
    free(dyn);
    return rc;
}

MULK_HC_UNUSED static __thread char* mulk_hc_dyn_slots[4] = { NULL, NULL, NULL, NULL };
MULK_HC_UNUSED static __thread size_t mulk_hc_dyn_caps[4] = { 0, 0, 0, 0 };
MULK_HC_UNUSED static __thread size_t mulk_hc_resp_slot = 0u;
MULK_HC_UNUSED static __thread int64_t mulk_hc_last_status_code = 0;

MULK_HC_UNUSED static inline const char* mulk_http_client_req(
    const char* method, const char* url, const char* extra_headers, const char* body
) {
    size_t slot = mulk_hc_resp_slot;
    mulk_hc_resp_slot = (mulk_hc_resp_slot + 1u) % 4u;
    if (!mulk_hc_dyn_slots[slot]) {
        mulk_hc_dyn_caps[slot] = 65536u;
        mulk_hc_dyn_slots[slot] = (char*)malloc(mulk_hc_dyn_caps[slot]);
        if (!mulk_hc_dyn_slots[slot]) { mulk_hc_dyn_caps[slot] = 0u; return ""; }
    }
    mulk_hc_dyn_slots[slot][0] = '\0';
    mulk_hc_last_status_code = 0;
    if (!method || !url) return mulk_hc_dyn_slots[slot];

    const char* b = body ? body : "";
    int status = 0;
    if (mulk_http_request_dyn(
            method, url, extra_headers ? extra_headers : "", b, strlen(b), 5000,
            &status, &mulk_hc_dyn_slots[slot], &mulk_hc_dyn_caps[slot]
        ) == 0) {
        mulk_hc_last_status_code = (int64_t)status;
    } else {
        mulk_hc_last_status_code = -1;
        if (mulk_hc_dyn_slots[slot]) mulk_hc_dyn_slots[slot][0] = '\0';
    }
    return mulk_hc_dyn_slots[slot] ? mulk_hc_dyn_slots[slot] : "";
}

MULK_HC_UNUSED static inline const char* mulk_http_client_get(const char* url) {
    return mulk_http_client_req("GET", url, "", "");
}

MULK_HC_UNUSED static inline const char* mulk_http_client_post(
    const char* url, const char* content_type, const char* body
) {
    char hdr[256];
    if (content_type && content_type[0]) {
        snprintf(hdr, sizeof(hdr), "Content-Type: %s\r\n", content_type);
    } else {
        snprintf(hdr, sizeof(hdr), "Content-Type: application/json\r\n");
    }
    return mulk_http_client_req("POST", url, hdr, body);
}

MULK_HC_UNUSED static inline int64_t mulk_http_client_last_status(void) {
    return mulk_hc_last_status_code;
}

/* Streaming HTTP/HTTPS client (`httpStreamOpen`, `httpStreamRead`, `httpStreamClose`) */
enum { MULK_HTTP_MAX_STREAMS = 8 };
typedef struct {
    int in_use;
    int fd;
    MulkTlsCtx* tctx;
    MulkTlsConn* tconn;
    char* overflow;
    size_t over_len;
    size_t over_off;
} MulkHttpStream;

MULK_HC_UNUSED static _Thread_local MulkHttpStream mulk_hc_streams[MULK_HTTP_MAX_STREAMS];

MULK_HC_UNUSED static inline int64_t mulk_http_stream_open(
    const char* method, const char* url, const char* extra_headers, const char* body
) {
    mulk_hc_last_status_code = 0;
    if (!method || !url) return -1;
    int slot = -1;
    for (int i = 0; i < MULK_HTTP_MAX_STREAMS; ++i) {
        if (!mulk_hc_streams[i].in_use) { slot = i; break; }
    }
    if (slot < 0) return -1;

    int is_tls = 0, port = 80;
    char host[256], path[1024];
    if (mulk_http_parse_url(url, &is_tls, host, sizeof(host), &port, path, sizeof(path)) != 0) return -1;
    int fd = mulk_http_tcp_connect(host, port, 5000);
    if (fd < 0) return -1;

    MulkTlsCtx* tctx = NULL;
    MulkTlsConn* tconn = NULL;
    if (is_tls) {
        int verify = 1;
        const char* env_insec = getenv("MULK_TLS_INSECURE");
        if (env_insec && strcmp(env_insec, "1") == 0) verify = 0;
        const char* ca = getenv("MULK_TLS_CA");
        tctx = mulk_tls_client_ctx_new(verify, (ca && ca[0]) ? ca : NULL, "\x08http/1.1", 9u);
        tconn = tctx ? mulk_tls_connect_fd(tctx, fd, host) : NULL;
        if (!tconn) {
            if (tctx) mulk_tls_ctx_free(tctx);
            mulk_sock_close_fd(fd);
            return -1;
        }
    }

    char host_hdr[300];
    if ((is_tls && port == 443) || (!is_tls && port == 80)) snprintf(host_hdr, sizeof(host_hdr), "%s", host);
    else snprintf(host_hdr, sizeof(host_hdr), "%s:%d", host, port);

    const char* b = body ? body : "";
    size_t blen = strlen(b);
    size_t hdr_cap = 2048u + (extra_headers ? strlen(extra_headers) : 0u);
    char* req_buf = (char*)malloc(hdr_cap + blen + 32u);
    if (!req_buf) {
        if (tconn) mulk_tls_close_conn(tconn);
        if (tctx) mulk_tls_ctx_free(tctx);
        mulk_sock_close_fd(fd);
        return -1;
    }
    int hn = (blen > 0u)
        ? snprintf(req_buf, hdr_cap, "%s %s HTTP/1.1\r\nHost: %s\r\nUser-Agent: mulk/0.4\r\nConnection: close\r\nContent-Length: %zu\r\n%s\r\n",
                   method, path, host_hdr, blen, extra_headers ? extra_headers : "")
        : snprintf(req_buf, hdr_cap, "%s %s HTTP/1.1\r\nHost: %s\r\nUser-Agent: mulk/0.4\r\nConnection: close\r\n%s\r\n",
                   method, path, host_hdr, extra_headers ? extra_headers : "");
    size_t total_send = (hn > 0 && (size_t)hn < hdr_cap) ? (size_t)hn : 0u;
    if (total_send > 0u && blen > 0u) { memcpy(req_buf + total_send, b, blen); total_send += blen; }

    ssize_t sent = (total_send == 0u) ? -1
        : (tconn ? mulk_tls_write_all_conn(tconn, req_buf, total_send) : mulk_sock_send_raw(fd, req_buf, total_send));
    free(req_buf);
    if (sent < 0) {
        if (tconn) mulk_tls_close_conn(tconn);
        if (tctx) mulk_tls_ctx_free(tctx);
        mulk_sock_close_fd(fd);
        return -1;
    }

    size_t hcap = 16384u, hgot = 0u;
    char* hbuf = (char*)malloc(hcap);
    if (!hbuf) {
        if (tconn) mulk_tls_close_conn(tconn);
        if (tctx) mulk_tls_ctx_free(tctx);
        mulk_sock_close_fd(fd);
        return -1;
    }
    const char* sep = NULL;
    while (!sep && hgot + 1u < hcap) {
        ssize_t n = tconn ? mulk_tls_read_conn(tconn, hbuf + hgot, hcap - 1u - hgot)
                          : mulk_sock_recv_raw(fd, hbuf + hgot, hcap - 1u - hgot);
        if (n <= 0) break;
        hgot += (size_t)n;
        hbuf[hgot] = '\0';
        sep = strstr(hbuf, "\r\n\r\n");
    }
    if (!sep) {
        free(hbuf);
        if (tconn) mulk_tls_close_conn(tconn);
        if (tctx) mulk_tls_ctx_free(tctx);
        mulk_sock_close_fd(fd);
        mulk_hc_last_status_code = -1;
        return -1;
    }
    const char* sp = strchr(hbuf, ' ');
    mulk_hc_last_status_code = sp ? (int64_t)atoi(sp + 1) : 0;
    size_t hdr_bytes = (size_t)(sep - hbuf) + 4u;
    size_t rem = hgot - hdr_bytes;

    memset(&mulk_hc_streams[slot], 0, sizeof(MulkHttpStream));
    mulk_hc_streams[slot].in_use = 1;
    mulk_hc_streams[slot].fd = fd;
    mulk_hc_streams[slot].tctx = tctx;
    mulk_hc_streams[slot].tconn = tconn;
    if (rem > 0u) {
        mulk_hc_streams[slot].overflow = (char*)malloc(rem + 1u);
        if (mulk_hc_streams[slot].overflow) {
            memcpy(mulk_hc_streams[slot].overflow, hbuf + hdr_bytes, rem);
            mulk_hc_streams[slot].overflow[rem] = '\0';
            mulk_hc_streams[slot].over_len = rem;
        }
    }
    free(hbuf);
    return (int64_t)slot;
}

MULK_HC_UNUSED static inline const char* mulk_http_stream_read(int64_t stream_id, int64_t max_bytes) {
    size_t slot = mulk_hc_resp_slot;
    mulk_hc_resp_slot = (mulk_hc_resp_slot + 1u) % 4u;
    if (!mulk_hc_dyn_slots[slot]) {
        mulk_hc_dyn_caps[slot] = 65536u;
        mulk_hc_dyn_slots[slot] = (char*)malloc(mulk_hc_dyn_caps[slot]);
        if (!mulk_hc_dyn_slots[slot]) return "";
    }
    char* out = mulk_hc_dyn_slots[slot];
    out[0] = '\0';
    if (stream_id < 0 || stream_id >= MULK_HTTP_MAX_STREAMS || !mulk_hc_streams[stream_id].in_use) return out;
    MulkHttpStream* st = &mulk_hc_streams[stream_id];
    size_t want = (max_bytes > 0) ? (size_t)max_bytes : 16384u;
    if (want + 1u > mulk_hc_dyn_caps[slot]) {
        size_t nc = mulk_hc_dyn_caps[slot];
        while (nc < want + 1u) nc *= 2u;
        char* nb = (char*)realloc(out, nc);
        if (nb) { out = nb; mulk_hc_dyn_slots[slot] = nb; mulk_hc_dyn_caps[slot] = nc; }
        else want = mulk_hc_dyn_caps[slot] - 1u;
    }
    if (st->overflow && st->over_off < st->over_len) {
        size_t avail = st->over_len - st->over_off;
        size_t take = avail < want ? avail : want;
        memcpy(out, st->overflow + st->over_off, take);
        out[take] = '\0';
        st->over_off += take;
        if (st->over_off >= st->over_len) {
            free(st->overflow);
            st->overflow = NULL;
            st->over_len = 0u;
            st->over_off = 0u;
        }
        return out;
    }
    ssize_t n = st->tconn
        ? mulk_tls_read_conn(st->tconn, out, want)
        : mulk_sock_recv_raw(st->fd, out, want);
    if (n <= 0) return out;
    out[(size_t)n] = '\0';
    return out;
}

MULK_HC_UNUSED static inline const char* mulk_http_stream_sse_next(int64_t stream_id) {
    size_t slot = mulk_hc_resp_slot;
    mulk_hc_resp_slot = (mulk_hc_resp_slot + 1u) % 4u;
    if (!mulk_hc_dyn_slots[slot]) {
        mulk_hc_dyn_caps[slot] = 65536u;
        mulk_hc_dyn_slots[slot] = (char*)malloc(mulk_hc_dyn_caps[slot]);
        if (!mulk_hc_dyn_slots[slot]) return "";
    }
    char* out = mulk_hc_dyn_slots[slot];
    out[0] = '\0';
    if (stream_id < 0 || stream_id >= MULK_HTTP_MAX_STREAMS || !mulk_hc_streams[stream_id].in_use) return out;
    MulkHttpStream* st = &mulk_hc_streams[stream_id];
    for (int attempt = 0; attempt < 16; ++attempt) {
        if (st->overflow && st->over_off < st->over_len) {
            char* cur = st->overflow + st->over_off;
            size_t avail = st->over_len - st->over_off;
            char* nl = (char*)memchr(cur, '\n', avail);
            if (nl) {
                size_t line_len = (size_t)(nl - cur);
                st->over_off += line_len + 1u;
                while (line_len > 0u && (cur[line_len - 1u] == '\r' || cur[line_len - 1u] == '\n')) line_len--;
                if (line_len >= 5u && strncmp(cur, "data:", 5) == 0) {
                    const char* payload = cur + 5;
                    size_t plen = line_len - 5u;
                    while (plen > 0u && *payload == ' ') { payload++; plen--; }
                    if (plen == 6u && strncmp(payload, "[DONE]", 6) == 0) return out;
                    if (plen + 1u > mulk_hc_dyn_caps[slot]) {
                        char* nb = (char*)realloc(out, plen + 1u);
                        if (nb) { out = nb; mulk_hc_dyn_slots[slot] = nb; mulk_hc_dyn_caps[slot] = plen + 1u; }
                        else plen = mulk_hc_dyn_caps[slot] - 1u;
                    }
                    memcpy(out, payload, plen);
                    out[plen] = '\0';
                    return out;
                }
                continue;
            }
        }
        char tmp[4096];
        ssize_t n = st->tconn
            ? mulk_tls_read_conn(st->tconn, tmp, sizeof(tmp) - 1u)
            : mulk_sock_recv_raw(st->fd, tmp, sizeof(tmp) - 1u);
        if (n <= 0) break;
        size_t rem = (st->overflow && st->over_off < st->over_len) ? (st->over_len - st->over_off) : 0u;
        char* nb = (char*)malloc(rem + (size_t)n + 1u);
        if (!nb) break;
        if (rem > 0u) memcpy(nb, st->overflow + st->over_off, rem);
        memcpy(nb + rem, tmp, (size_t)n);
        nb[rem + (size_t)n] = '\0';
        free(st->overflow);
        st->overflow = nb;
        st->over_off = 0u;
        st->over_len = rem + (size_t)n;
    }
    return out;
}

MULK_HC_UNUSED static inline int64_t mulk_http_stream_close(int64_t stream_id) {
    if (stream_id < 0 || stream_id >= MULK_HTTP_MAX_STREAMS || !mulk_hc_streams[stream_id].in_use) return -1;
    MulkHttpStream* st = &mulk_hc_streams[stream_id];
    free(st->overflow);
    if (st->tconn) mulk_tls_close_conn(st->tconn);
    if (st->tctx) mulk_tls_ctx_free(st->tctx);
    if (st->fd >= 0) mulk_sock_close_fd(st->fd);
    memset(st, 0, sizeof(MulkHttpStream));
    return 0;
}

#endif
