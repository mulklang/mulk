// std/net/socket_rt.h
// Generic Production TCP & TLS 1.3 Client/Server Sockets for Linux & macOS
#ifndef MULK_SOCKET_RT_H
#define MULK_SOCKET_RT_H

#if defined(__linux__)
#ifndef _DEFAULT_SOURCE
#define _DEFAULT_SOURCE 1
#endif
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif
#endif

#include "std/net/http_client_rt.h"
#include "std/net/tls_rt.h"
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#if !defined(_WIN32)
#include <sys/socket.h>
#include <unistd.h>
#endif

#if defined(__GNUC__) || defined(__clang__)
#define MULK_SOCK_UNUSED __attribute__((unused))
#else
#define MULK_SOCK_UNUSED
#endif

enum { MULK_SOCK_MAX = 32 };

typedef struct {
    int in_use;
    int fd;
    MulkTlsCtx* tls_ctx;
    MulkTlsConn* tls_conn;
} MulkSockSlot;

MULK_SOCK_UNUSED static MulkSockSlot mulk_sock_slots[MULK_SOCK_MAX];
#if defined(_MSC_VER) && !defined(__clang__)
MULK_SOCK_UNUSED static __declspec(thread) char mulk_sock_recv_buf[65536];
#else
MULK_SOCK_UNUSED static _Thread_local char mulk_sock_recv_buf[65536];
#endif

static inline int64_t mulk_sock_connect_impl(const char* host, int64_t port, int use_tls, bool verify_peer) {
    if (!host || !host[0] || port <= 0 || port > 65535) return -1;
    for (int i = 0; i < MULK_SOCK_MAX; ++i) {
        if (!mulk_sock_slots[i].in_use) {
            int fd = mulk_http_tcp_connect(host, (int)port, 3000);
            if (fd < 0) return -1;
            MulkTlsCtx* tctx = NULL;
            MulkTlsConn* tconn = NULL;
            if (use_tls) {
                const char* ca = getenv("MULK_TLS_CA");
                tctx = mulk_tls_client_ctx_new(verify_peer ? 1 : 0, (ca && ca[0]) ? ca : NULL, NULL, 0u);
                tconn = tctx ? mulk_tls_connect_fd(tctx, fd, host) : NULL;
                if (!tconn) {
                    if (tctx) mulk_tls_ctx_free(tctx);
                    mulk_sock_close_fd(fd);
                    return -1;
                }
            }
            mulk_sock_slots[i].in_use = 1;
            mulk_sock_slots[i].fd = fd;
            mulk_sock_slots[i].tls_ctx = tctx;
            mulk_sock_slots[i].tls_conn = tconn;
            return (int64_t)(i + 1);
        }
    }
    return -1;
}

MULK_SOCK_UNUSED static inline int64_t mulk_tcp_connect(const char* host, int64_t port) {
    return mulk_sock_connect_impl(host, port, 0, false);
}

MULK_SOCK_UNUSED static inline int64_t mulk_tls_connect_sock(const char* host, int64_t port, bool verify_peer) {
    return mulk_sock_connect_impl(host, port, 1, verify_peer);
}

MULK_SOCK_UNUSED static inline int64_t mulk_sock_send(int64_t handle, const char* data) {
    int idx = (int)handle - 1;
    if (idx < 0 || idx >= MULK_SOCK_MAX || !mulk_sock_slots[idx].in_use || !data) return -1;
    MulkSockSlot* s = &mulk_sock_slots[idx];
    size_t len = strlen(data);
    if (s->tls_conn) return (int64_t)mulk_tls_write_all_conn(s->tls_conn, data, len);
    size_t sent = 0u;
    while (sent < len) {
        ssize_t n = mulk_sock_send_raw(s->fd, data + sent, len - sent);
        if (n <= 0) return -1;
        sent += (size_t)n;
    }
    return (int64_t)sent;
}

MULK_SOCK_UNUSED static inline const char* mulk_sock_recv(int64_t handle, int64_t max_bytes) {
    mulk_sock_recv_buf[0] = '\0';
    int idx = (int)handle - 1;
    if (idx < 0 || idx >= MULK_SOCK_MAX || !mulk_sock_slots[idx].in_use) return mulk_sock_recv_buf;
    MulkSockSlot* s = &mulk_sock_slots[idx];
    size_t want = (max_bytes > 0 && max_bytes < (int64_t)sizeof(mulk_sock_recv_buf))
        ? (size_t)max_bytes
        : (sizeof(mulk_sock_recv_buf) - 1u);
    ssize_t n = s->tls_conn
        ? mulk_tls_read_conn(s->tls_conn, mulk_sock_recv_buf, want)
        : mulk_sock_recv_raw(s->fd, mulk_sock_recv_buf, want);
    if (n > 0) mulk_sock_recv_buf[n] = '\0';
    return mulk_sock_recv_buf;
}

MULK_SOCK_UNUSED static inline int64_t mulk_sock_close(int64_t handle) {
    int idx = (int)handle - 1;
    if (idx < 0 || idx >= MULK_SOCK_MAX || !mulk_sock_slots[idx].in_use) return -1;
    MulkSockSlot* s = &mulk_sock_slots[idx];
    if (s->tls_conn) { mulk_tls_close_conn(s->tls_conn); s->tls_conn = NULL; }
    if (s->tls_ctx) { mulk_tls_ctx_free(s->tls_ctx); s->tls_ctx = NULL; }
    if (s->fd >= 0) { mulk_sock_close_fd(s->fd); s->fd = -1; }
    s->in_use = 0;
    return 0;
}

#endif
