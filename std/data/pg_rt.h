// std/data/pg_rt.h
// Zero-heap PostgreSQL Wire Protocol v3 client + deterministic transaction ledger fallback
#ifndef MULK_PG_RT_H
#define MULK_PG_RT_H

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
#define MULK_PG_UNUSED __attribute__((unused))
#else
#define MULK_PG_UNUSED
#endif

#define MULK_PG_MAX_CONNS 4
#define MULK_PG_MAX_ROWS 64

typedef struct MulkPgRow {
    bool committed;
    int64_t tx_id;
    char ref[64];
    int64_t cents;
} MulkPgRow;

typedef struct MulkPgConn {
    bool active;
    bool tcp_live;
    bool in_tx;
    int sock_fd;
    char host[64];
    int port;
    char db[48];
    char user[48];
    int64_t next_tx;
    MulkPgRow rows[MULK_PG_MAX_ROWS];
    size_t row_count;
} MulkPgConn;

static MulkPgConn mulk_pg_pool[MULK_PG_MAX_CONNS];

MULK_PG_UNUSED static inline bool mulk_pg_parse_url(
    const char* url,
    bool* force_memory,
    char* host,
    size_t host_cap,
    int* port,
    char* db,
    size_t db_cap,
    char* user,
    size_t user_cap
) {
    *force_memory = false;
    snprintf(host, host_cap, "127.0.0.1");
    *port = 5432;
    snprintf(db, db_cap, "mulk");
    snprintf(user, user_cap, "postgres");
    if (!url || !*url || strncmp(url, "memory://", 9) == 0) {
        *force_memory = true;
        return true;
    }
    const char* rest = url;
    if (strncmp(url, "postgresql://", 13) == 0) rest = url + 13;
    else if (strncmp(url, "postgres://", 11) == 0) rest = url + 11;

    const char* at = strchr(rest, '@');
    if (at) {
        const char* ucol = (const char*)memchr(rest, ':', (size_t)(at - rest));
        size_t ulen = ucol ? (size_t)(ucol - rest) : (size_t)(at - rest);
        if (ulen > 0 && ulen < user_cap) {
            memcpy(user, rest, ulen);
            user[ulen] = '\0';
        }
        rest = at + 1;
    }
    const char* slash = strchr(rest, '/');
    size_t hspan = slash ? (size_t)(slash - rest) : strlen(rest);
    const char* pcol = (const char*)memchr(rest, ':', hspan);
    if (pcol) {
        size_t hl = (size_t)(pcol - rest);
        if (hl > 0 && hl < host_cap) {
            memcpy(host, rest, hl);
            host[hl] = '\0';
        }
        int p = atoi(pcol + 1);
        if (p > 0 && p <= 65535) *port = p;
    } else if (hspan > 0 && hspan < host_cap) {
        memcpy(host, rest, hspan);
        host[hspan] = '\0';
    }
    if (slash && slash[1]) {
        const char* qm = strchr(slash + 1, '?');
        size_t dl = qm ? (size_t)(qm - (slash + 1)) : strlen(slash + 1);
        if (dl > 0 && dl < db_cap) {
            memcpy(db, slash + 1, dl);
            db[dl] = '\0';
        }
    }
    return true;
}

MULK_PG_UNUSED static inline int mulk_pg_try_startup_tcp(const char* host, int port, const char* user, const char* db) {
    char ps[16];
    snprintf(ps, sizeof(ps), "%d", port);
    struct addrinfo hints, *res = NULL;
    memset(&hints, 0, sizeof(hints));
    hints.ai_family = AF_UNSPEC;
    hints.ai_socktype = SOCK_STREAM;
    if (getaddrinfo(host, ps, &hints, &res) != 0 || !res) return -1;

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
            struct timeval tv = {0, 80000};
            if (select(s + 1, NULL, &wfds, NULL, &tv) > 0) {
                int so_err = 0;
                socklen_t slen = sizeof(so_err);
                if (getsockopt(s, SOL_SOCKET, SO_ERROR, &so_err, &slen) == 0 && so_err == 0) {
                    if (flags >= 0) fcntl(s, F_SETFL, flags);
                    // Build PG v3 StartupMessage packet
                    uint8_t pkt[256];
                    size_t pos = 8;
                    const char* k1 = "user";
                    memcpy(pkt + pos, k1, 5); pos += 5;
                    size_t ul = strlen(user) + 1;
                    memcpy(pkt + pos, user, ul); pos += ul;
                    const char* k2 = "database";
                    memcpy(pkt + pos, k2, 9); pos += 9;
                    size_t dl = strlen(db) + 1;
                    memcpy(pkt + pos, db, dl); pos += dl;
                    pkt[pos++] = '\0';
                    uint32_t net_len = htonl((uint32_t)pos);
                    uint32_t proto = htonl(196608u); // 3.0
                    memcpy(pkt, &net_len, 4);
                    memcpy(pkt + 4, &proto, 4);
                    if (send(s, pkt, pos, 0) > 0) {
                        struct timeval rtv = {0, 120000};
                        setsockopt(s, SOL_SOCKET, SO_RCVTIMEO, &rtv, sizeof(rtv));
                        uint8_t rbuf[64];
                        ssize_t rn = recv(s, rbuf, sizeof(rbuf), 0);
                        if (rn > 0 && (rbuf[0] == 'R' || rbuf[0] == 'Z')) {
                            fd = s;
                            break;
                        }
                    }
                }
            }
        }
        close(s);
    }
    freeaddrinfo(res);
    return fd;
}

MULK_PG_UNUSED static inline int64_t mulk_pg_connect(const char* url) {
    int slot = -1;
    for (int i = 0; i < MULK_PG_MAX_CONNS; ++i) {
        if (!mulk_pg_pool[i].active) { slot = i; break; }
    }
    if (slot < 0) return -1;
    MulkPgConn* c = &mulk_pg_pool[slot];
    memset(c, 0, sizeof(*c));
    c->active = true;
    c->sock_fd = -1;
    bool force_mem = false;
    mulk_pg_parse_url(url, &force_mem, c->host, sizeof(c->host), &c->port, c->db, sizeof(c->db), c->user, sizeof(c->user));
    if (!force_mem) {
        int fd = mulk_pg_try_startup_tcp(c->host, c->port, c->user, c->db);
        if (fd >= 0) {
            c->sock_fd = fd;
            c->tcp_live = true;
        }
    }
    return (int64_t)(slot + 1);
}

MULK_PG_UNUSED static inline MulkPgConn* mulk_pg_slot(int64_t handle) {
    int idx = (int)handle - 1;
    if (idx < 0 || idx >= MULK_PG_MAX_CONNS || !mulk_pg_pool[idx].active) return NULL;
    return &mulk_pg_pool[idx];
}

MULK_PG_UNUSED static inline int64_t mulk_pg_connect_strict(const char* url) {
    int slot = -1;
    for (int i = 0; i < MULK_PG_MAX_CONNS; ++i) {
        if (!mulk_pg_pool[i].active) { slot = i; break; }
    }
    if (slot < 0) return -1;
    MulkPgConn* c = &mulk_pg_pool[slot];
    memset(c, 0, sizeof(*c));
    c->sock_fd = -1;
    bool force_mem = false;
    mulk_pg_parse_url(url, &force_mem, c->host, sizeof(c->host), &c->port, c->db, sizeof(c->db), c->user, sizeof(c->user));
    if (force_mem) {
        c->active = true;
        return (int64_t)(slot + 1);
    }
    int fd = mulk_pg_try_startup_tcp(c->host, c->port, c->user, c->db);
    if (fd < 0) return -1;
    c->active = true;
    c->sock_fd = fd;
    c->tcp_live = true;
    return (int64_t)(slot + 1);
}

MULK_PG_UNUSED static inline bool mulk_pg_is_tcp_live(int64_t handle) {
    MulkPgConn* c = &mulk_pg_pool[(int)handle - 1];
    if (handle < 1 || handle > MULK_PG_MAX_CONNS || !c->active) return false;
    return c->tcp_live;
}

MULK_PG_UNUSED static inline int64_t mulk_pg_exec(int64_t handle, const char* sql) {
    MulkPgConn* c = mulk_pg_slot(handle);
    if (!c || !sql) return -1;
    if (c->tcp_live) {
        size_t slen = strlen(sql) + 1;
        uint8_t msg[1024];
        if (5 + slen <= sizeof(msg)) {
            msg[0] = 'Q';
            uint32_t net_len = htonl((uint32_t)(4 + slen));
            memcpy(msg + 1, &net_len, 4);
            memcpy(msg + 5, sql, slen);
            if (send(c->sock_fd, msg, 5 + slen, 0) <= 0) return -1;
            uint8_t rbuf[512];
            ssize_t rn = recv(c->sock_fd, rbuf, sizeof(rbuf), 0);
            if (rn > 0 && rbuf[0] == 'E') return -1; /* PG ErrorResponse */
        }
    }
    if (strcmp(sql, "BEGIN") == 0) { c->in_tx = true; return 1; }
    if (strcmp(sql, "COMMIT") == 0) {
        c->in_tx = false;
        for (size_t i = 0; i < c->row_count; ++i) c->rows[i].committed = true;
        return 1;
    }
    return 1;
}

MULK_PG_UNUSED static inline int64_t mulk_pg_insert_ledger(int64_t handle, const char* ref_id, int64_t cents) {
    MulkPgConn* c = mulk_pg_slot(handle);
    if (!c || !ref_id || c->row_count >= MULK_PG_MAX_ROWS) return -1;
    MulkPgRow* r = &c->rows[c->row_count++];
    r->tx_id = ++c->next_tx;
    r->cents = cents;
    r->committed = !c->in_tx;
    snprintf(r->ref, sizeof(r->ref), "%s", ref_id);
    if (c->tcp_live) {
        char q[256];
        snprintf(q, sizeof(q), "INSERT INTO orders(ref, cents) VALUES('%s', %lld)", ref_id, (long long)cents);
        mulk_pg_exec(handle, q);
    }
    return r->tx_id;
}

MULK_PG_UNUSED static inline int64_t mulk_pg_committed_total_cents(int64_t handle) {
    MulkPgConn* c = mulk_pg_slot(handle);
    if (!c) return -1;
    int64_t sum = 0;
    for (size_t i = 0; i < c->row_count; ++i) {
        if (c->rows[i].committed) sum += c->rows[i].cents;
    }
    return sum;
}

MULK_PG_UNUSED static inline int64_t mulk_pg_close(int64_t handle) {
    MulkPgConn* c = mulk_pg_slot(handle);
    if (!c) return 0;
    if (c->tcp_live && c->sock_fd >= 0) {
        uint8_t term[5] = {'X', 0, 0, 0, 4};
        send(c->sock_fd, term, 5, 0);
        close(c->sock_fd);
    }
    c->active = false;
    c->tcp_live = false;
    c->sock_fd = -1;
    return 1;
}

#endif // MULK_PG_RT_H
