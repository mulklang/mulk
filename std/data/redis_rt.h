// std/data/redis_rt.h
// Zero-heap Redis & Valkey RESP3 client with live POSIX TCP transport + deterministic local fallback
#ifndef MULK_REDIS_RT_H
#define MULK_REDIS_RT_H

#include "std/net/tls_rt.h"
#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <netdb.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/select.h>
#include <sys/socket.h>
#include <unistd.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_RD_UNUSED __attribute__((unused))
#else
#define MULK_RD_UNUSED
#endif

#define MULK_REDIS_MAX_CONNS 8
#define MULK_REDIS_MAX_KV 128
#define MULK_REDIS_MAX_LIST_ITEMS 64

typedef struct MulkRedisKv {
    bool used;
    char key[96];
    char val[256];
} MulkRedisKv;

typedef struct MulkRedisConn {
    bool active;
    bool is_valkey;
    bool use_tls;
    bool tls_verify;
    bool tcp_live;
    int sock_fd;
    char host[64];
    int port;
    char tls_ca[256];
    MulkTlsCtx* tls_ctx;
    MulkTlsConn* tls_conn;
    MulkRedisKv kv[MULK_REDIS_MAX_KV];
    char list_keys[16][64];
    char list_vals[16][MULK_REDIS_MAX_LIST_ITEMS][256];
    size_t list_lens[16];
    size_t list_count;
    char last_reply[256];
} MulkRedisConn;

static MulkRedisConn mulk_redis_pool[MULK_REDIS_MAX_CONNS];

MULK_RD_UNUSED static inline bool mulk_redis_parse_url(
    const char* url,
    bool* is_valkey,
    bool* use_tls,
    bool* tls_verify,
    char* tls_ca,
    size_t tls_ca_cap,
    bool* force_memory,
    char* host,
    size_t host_cap,
    int* port
) {
    *is_valkey = false;
    *use_tls = false;
    *tls_verify = false;
    if (tls_ca && tls_ca_cap > 0u) tls_ca[0] = '\0';
    *force_memory = false;
    snprintf(host, host_cap, "127.0.0.1");
    *port = 6379;
    if (!url || !*url) {
        *force_memory = true;
        return true;
    }
    const char* rest = url;
    if (strncmp(url, "valkeys://", 10) == 0) {
        *is_valkey = true;
        *use_tls = true;
        rest = url + 10;
    } else if (strncmp(url, "valkey://", 9) == 0) {
        *is_valkey = true;
        rest = url + 9;
    } else if (strncmp(url, "rediss://", 9) == 0) {
        *use_tls = true;
        rest = url + 9;
    } else if (strncmp(url, "redis://", 8) == 0) {
        rest = url + 8;
    } else if (strncmp(url, "memory://", 9) == 0) {
        *force_memory = true;
        return true;
    }
    char opt[32];
    if (mulk_tls_url_param(url, "tls", opt, sizeof(opt)) && strcmp(opt, "true") == 0) *use_tls = true;
    if (mulk_tls_url_param(url, "verify", opt, sizeof(opt)) &&
        (strcmp(opt, "full") == 0 || strcmp(opt, "1") == 0 || strcmp(opt, "true") == 0)) {
        *tls_verify = true;
    }
    if (tls_ca && tls_ca_cap > 0u) {
        (void)mulk_tls_url_param(url, "ca", tls_ca, tls_ca_cap);
    }
    const char* at = strchr(rest, '@');
    if (at) rest = at + 1;
    const char* q = strchr(rest, '?');
    const char* slash = strchr(rest, '/');
    const char* end = rest + strlen(rest);
    if (slash && slash < end) end = slash;
    if (q && q < end) end = q;
    size_t span = (size_t)(end - rest);
    const char* colon = (const char*)memchr(rest, ':', span);
    if (colon) {
        size_t hlen = (size_t)(colon - rest);
        if (hlen > 0 && hlen < host_cap) {
            memcpy(host, rest, hlen);
            host[hlen] = '\0';
        }
        int p = atoi(colon + 1);
        if (p > 0 && p <= 65535) *port = p;
    } else if (span > 0 && span < host_cap) {
        memcpy(host, rest, span);
        host[span] = '\0';
    }
    return true;
}

MULK_RD_UNUSED static inline int mulk_redis_try_tcp(const char* host, int port) {
    char port_s[16];
    snprintf(port_s, sizeof(port_s), "%d", port);
    struct addrinfo hints;
    memset(&hints, 0, sizeof(hints));
    hints.ai_family = AF_UNSPEC;
    hints.ai_socktype = SOCK_STREAM;
    struct addrinfo* res = NULL;
    if (getaddrinfo(host, port_s, &hints, &res) != 0 || !res) return -1;

    int fd = -1;
    for (struct addrinfo* it = res; it; it = it->ai_next) {
        int s = socket(it->ai_family, it->ai_socktype, it->ai_protocol);
        if (s < 0) continue;
        int flags = fcntl(s, F_GETFL, 0);
        if (flags >= 0) fcntl(s, F_SETFL, flags | O_NONBLOCK);
        int rc = connect(s, it->ai_addr, it->ai_addrlen);
        if (rc == 0 || (rc < 0 && errno == EINPROGRESS)) {
            fd_set wfds;
            FD_ZERO(&wfds);
            FD_SET(s, &wfds);
            struct timeval tv;
            tv.tv_sec = 0;
            tv.tv_usec = 80000; // 80 ms connect guard
            if (select(s + 1, NULL, &wfds, NULL, &tv) > 0) {
                int so_err = 0;
                socklen_t slen = sizeof(so_err);
                if (getsockopt(s, SOL_SOCKET, SO_ERROR, &so_err, &slen) == 0 && so_err == 0) {
                    if (flags >= 0) fcntl(s, F_SETFL, flags);
                    struct timeval rtv;
                    rtv.tv_sec = 0;
                    rtv.tv_usec = 150000;
                    setsockopt(s, SOL_SOCKET, SO_RCVTIMEO, &rtv, sizeof(rtv));
                    fd = s;
                    break;
                }
            }
        }
        close(s);
    }
    freeaddrinfo(res);
    return fd;
}

MULK_RD_UNUSED static inline int mulk_redis_send_resp_io(
    int fd, MulkTlsConn* tls, const char* req, size_t req_len, char* resp, size_t cap
) {
    if (fd < 0 || !req || !resp || cap == 0) return -1;
    ssize_t sn = tls ? mulk_tls_write_all_conn(tls, req, req_len) : send(fd, req, req_len, 0);
    if (sn < 0) return -1;
    ssize_t n = tls ? mulk_tls_read_conn(tls, resp, cap - 1) : recv(fd, resp, cap - 1, 0);
    if (n <= 0) return -1;
    resp[n] = '\0';
    return (int)n;
}

MULK_RD_UNUSED static inline int mulk_redis_send_resp(int fd, const char* req, size_t req_len, char* resp, size_t cap) {
    return mulk_redis_send_resp_io(fd, NULL, req, req_len, resp, cap);
}

MULK_RD_UNUSED static inline int64_t mulk_redis_connect(const char* url) {
    int slot = -1;
    for (int i = 0; i < MULK_REDIS_MAX_CONNS; ++i) {
        if (!mulk_redis_pool[i].active) { slot = i; break; }
    }
    if (slot < 0) return -1;

    MulkRedisConn* c = &mulk_redis_pool[slot];
    memset(c, 0, sizeof(*c));
    c->active = true;
    c->sock_fd = -1;

    bool force_mem = false;
    mulk_redis_parse_url(
        url, &c->is_valkey, &c->use_tls, &c->tls_verify, c->tls_ca, sizeof(c->tls_ca),
        &force_mem, c->host, sizeof(c->host), &c->port
    );
    if (!force_mem) {
        int fd = mulk_redis_try_tcp(c->host, c->port);
        if (fd >= 0) {
            MulkTlsCtx* tctx = NULL;
            MulkTlsConn* tconn = NULL;
            bool tls_ok = true;
            if (c->use_tls) {
                tls_ok = false;
                tctx = mulk_tls_client_ctx_new(c->tls_verify ? 1 : 0, c->tls_ca[0] ? c->tls_ca : NULL, NULL, 0);
                if (tctx) {
                    tconn = mulk_tls_connect_fd(tctx, fd, c->host);
                    if (tconn) tls_ok = true;
                }
            }
            char ping_resp[64];
            if (tls_ok &&
                mulk_redis_send_resp_io(fd, tconn, "*1\r\n$4\r\nPING\r\n", 14, ping_resp, sizeof(ping_resp)) > 0 &&
                (strncmp(ping_resp, "+PONG", 5) == 0)) {
                c->sock_fd = fd;
                c->tls_ctx = tctx;
                c->tls_conn = tconn;
                c->tcp_live = true;
            } else {
                if (tconn) mulk_tls_close_conn(tconn);
                if (tctx) mulk_tls_ctx_free(tctx);
                close(fd);
            }
        }
    }
    return (int64_t)(slot + 1);
}

MULK_RD_UNUSED static inline MulkRedisConn* mulk_redis_slot(int64_t handle) {
    int idx = (int)handle - 1;
    if (idx < 0 || idx >= MULK_REDIS_MAX_CONNS || !mulk_redis_pool[idx].active) return NULL;
    return &mulk_redis_pool[idx];
}

MULK_RD_UNUSED static inline int64_t mulk_redis_is_live_tcp(int64_t handle) {
    MulkRedisConn* c = mulk_redis_slot(handle);
    return (c && c->tcp_live) ? 1 : 0;
}

MULK_RD_UNUSED static inline int64_t mulk_redis_is_valkey_mode(int64_t handle) {
    MulkRedisConn* c = mulk_redis_slot(handle);
    return (c && c->is_valkey) ? 1 : 0;
}

MULK_RD_UNUSED static inline int64_t mulk_redis_ping_conn(int64_t handle) {
    MulkRedisConn* c = mulk_redis_slot(handle);
    if (!c) return 0;
    if (c->tcp_live) {
        char resp[64];
        if (mulk_redis_send_resp_io(c->sock_fd, c->tls_conn, "*1\r\n$4\r\nPING\r\n", 14, resp, sizeof(resp)) > 0 &&
            strncmp(resp, "+PONG", 5) == 0) {
            return 1;
        }
    }
    return 1;
}

MULK_RD_UNUSED static inline int64_t mulk_redis_set(int64_t handle, const char* key, const char* val) {
    MulkRedisConn* c = mulk_redis_slot(handle);
    if (!c || !key || !val) return -1;
    if (c->tcp_live) {
        char frame[512];
        int fn = snprintf(frame, sizeof(frame), "*3\r\n$3\r\nSET\r\n$%zu\r\n%s\r\n$%zu\r\n%s\r\n",
                          strlen(key), key, strlen(val), val);
        char resp[64];
        if (fn > 0 && (size_t)fn < sizeof(frame) &&
            mulk_redis_send_resp_io(c->sock_fd, c->tls_conn, frame, (size_t)fn, resp, sizeof(resp)) > 0) {
            return (resp[0] == '+') ? 1 : -1;
        }
    }
    int free_i = -1;
    for (int i = 0; i < MULK_REDIS_MAX_KV; ++i) {
        if (c->kv[i].used && strcmp(c->kv[i].key, key) == 0) {
            snprintf(c->kv[i].val, sizeof(c->kv[i].val), "%s", val);
            return 1;
        }
        if (!c->kv[i].used && free_i < 0) free_i = i;
    }
    if (free_i < 0) return -1;
    c->kv[free_i].used = true;
    snprintf(c->kv[free_i].key, sizeof(c->kv[free_i].key), "%s", key);
    snprintf(c->kv[free_i].val, sizeof(c->kv[free_i].val), "%s", val);
    return 1;
}

MULK_RD_UNUSED static inline const char* mulk_redis_get_str(int64_t handle, const char* key) {
    MulkRedisConn* c = mulk_redis_slot(handle);
    if (!c || !key) return "";
    c->last_reply[0] = '\0';
    if (c->tcp_live) {
        char frame[256];
        int fn = snprintf(frame, sizeof(frame), "*2\r\n$3\r\nGET\r\n$%zu\r\n%s\r\n", strlen(key), key);
        char resp[512];
        if (fn > 0 && (size_t)fn < sizeof(frame) &&
            mulk_redis_send_resp_io(c->sock_fd, c->tls_conn, frame, (size_t)fn, resp, sizeof(resp)) > 0) {
            if (resp[0] == '$') {
                const char* nl = strchr(resp, '\n');
                long blen = atol(resp + 1);
                if (nl && blen >= 0) {
                    size_t copy = (size_t)blen < sizeof(c->last_reply) - 1 ? (size_t)blen : sizeof(c->last_reply) - 1;
                    memcpy(c->last_reply, nl + 1, copy);
                    c->last_reply[copy] = '\0';
                    return c->last_reply;
                }
            }
            return "";
        }
    }
    for (int i = 0; i < MULK_REDIS_MAX_KV; ++i) {
        if (c->kv[i].used && strcmp(c->kv[i].key, key) == 0) {
            snprintf(c->last_reply, sizeof(c->last_reply), "%s", c->kv[i].val);
            return c->last_reply;
        }
    }
    return "";
}

MULK_RD_UNUSED static inline int64_t mulk_redis_incr(int64_t handle, const char* key) {
    MulkRedisConn* c = mulk_redis_slot(handle);
    if (!c || !key) return -1;
    if (c->tcp_live) {
        char frame[256];
        int fn = snprintf(frame, sizeof(frame), "*2\r\n$4\r\nINCR\r\n$%zu\r\n%s\r\n", strlen(key), key);
        char resp[64];
        if (fn > 0 && (size_t)fn < sizeof(frame) &&
            mulk_redis_send_resp_io(c->sock_fd, c->tls_conn, frame, (size_t)fn, resp, sizeof(resp)) > 0 &&
            resp[0] == ':') {
            return (int64_t)atoll(resp + 1);
        }
    }
    const char* cur = mulk_redis_get_str(handle, key);
    int64_t next = (cur && *cur) ? (int64_t)atoll(cur) + 1 : 1;
    char buf[32];
    snprintf(buf, sizeof(buf), "%lld", (long long)next);
    mulk_redis_set(handle, key, buf);
    return next;
}

MULK_RD_UNUSED static inline int64_t mulk_redis_del(int64_t handle, const char* key) {
    MulkRedisConn* c = mulk_redis_slot(handle);
    if (!c || !key) return 0;
    if (c->tcp_live) {
        char frame[256];
        int fn = snprintf(frame, sizeof(frame), "*2\r\n$3\r\nDEL\r\n$%zu\r\n%s\r\n", strlen(key), key);
        char resp[64];
        if (fn > 0 && (size_t)fn < sizeof(frame) &&
            mulk_redis_send_resp_io(c->sock_fd, c->tls_conn, frame, (size_t)fn, resp, sizeof(resp)) > 0 &&
            resp[0] == ':') {
            return (int64_t)atoll(resp + 1);
        }
    }
    for (int i = 0; i < MULK_REDIS_MAX_KV; ++i) {
        if (c->kv[i].used && strcmp(c->kv[i].key, key) == 0) {
            c->kv[i].used = false;
            return 1;
        }
    }
    return 0;
}

MULK_RD_UNUSED static inline int mulk_redis_find_or_add_list(MulkRedisConn* c, const char* list_key) {
    for (size_t i = 0; i < c->list_count; ++i) {
        if (strcmp(c->list_keys[i], list_key) == 0) return (int)i;
    }
    if (c->list_count >= 16) return -1;
    int idx = (int)c->list_count++;
    snprintf(c->list_keys[idx], sizeof(c->list_keys[idx]), "%s", list_key);
    c->list_lens[idx] = 0;
    return idx;
}

MULK_RD_UNUSED static inline int64_t mulk_redis_rpush(int64_t handle, const char* list_key, const char* item) {
    MulkRedisConn* c = mulk_redis_slot(handle);
    if (!c || !list_key || !item) return -1;
    if (c->tcp_live) {
        char frame[512];
        int fn = snprintf(frame, sizeof(frame), "*3\r\n$5\r\nRPUSH\r\n$%zu\r\n%s\r\n$%zu\r\n%s\r\n",
                          strlen(list_key), list_key, strlen(item), item);
        char resp[64];
        if (fn > 0 && (size_t)fn < sizeof(frame) &&
            mulk_redis_send_resp_io(c->sock_fd, c->tls_conn, frame, (size_t)fn, resp, sizeof(resp)) > 0 &&
            resp[0] == ':') {
            return (int64_t)atoll(resp + 1);
        }
    }
    int li = mulk_redis_find_or_add_list(c, list_key);
    if (li < 0 || c->list_lens[li] >= MULK_REDIS_MAX_LIST_ITEMS) return -1;
    snprintf(c->list_vals[li][c->list_lens[li]++], 256, "%s", item);
    return (int64_t)c->list_lens[li];
}

MULK_RD_UNUSED static inline const char* mulk_redis_lpop_str(int64_t handle, const char* list_key) {
    MulkRedisConn* c = mulk_redis_slot(handle);
    if (!c || !list_key) return "";
    c->last_reply[0] = '\0';
    if (c->tcp_live) {
        char frame[256];
        int fn = snprintf(frame, sizeof(frame), "*2\r\n$4\r\nLPOP\r\n$%zu\r\n%s\r\n", strlen(list_key), list_key);
        char resp[512];
        if (fn > 0 && (size_t)fn < sizeof(frame) &&
            mulk_redis_send_resp_io(c->sock_fd, c->tls_conn, frame, (size_t)fn, resp, sizeof(resp)) > 0 &&
            resp[0] == '$') {
            const char* nl = strchr(resp, '\n');
            long blen = atol(resp + 1);
            if (nl && blen >= 0) {
                size_t copy = (size_t)blen < sizeof(c->last_reply) - 1 ? (size_t)blen : sizeof(c->last_reply) - 1;
                memcpy(c->last_reply, nl + 1, copy);
                c->last_reply[copy] = '\0';
                return c->last_reply;
            }
            return "";
        }
    }
    int li = mulk_redis_find_or_add_list(c, list_key);
    if (li < 0 || c->list_lens[li] == 0) return "";
    snprintf(c->last_reply, sizeof(c->last_reply), "%s", c->list_vals[li][0]);
    for (size_t i = 1; i < c->list_lens[li]; ++i) {
        memcpy(c->list_vals[li][i - 1], c->list_vals[li][i], 256);
    }
    c->list_lens[li]--;
    return c->last_reply;
}

MULK_RD_UNUSED static inline int64_t mulk_redis_close(int64_t handle) {
    MulkRedisConn* c = mulk_redis_slot(handle);
    if (!c) return 0;
    if (c->tls_conn) {
        mulk_tls_close_conn(c->tls_conn);
        c->tls_conn = NULL;
    }
    if (c->tls_ctx) {
        mulk_tls_ctx_free(c->tls_ctx);
        c->tls_ctx = NULL;
    }
    if (c->tcp_live && c->sock_fd >= 0) close(c->sock_fd);
    c->active = false;
    c->tcp_live = false;
    c->sock_fd = -1;
    return 1;
}

#endif // MULK_REDIS_RT_H
