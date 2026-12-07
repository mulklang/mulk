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

static inline ssize_t mulk_pg_safe_send(int fd, const void* buf, size_t len) {
#ifdef MSG_NOSIGNAL
    return send(fd, buf, len, MSG_NOSIGNAL);
#else
    return send(fd, buf, len, 0);
#endif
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
#ifdef SO_NOSIGPIPE
        int on = 1;
        (void)setsockopt(s, SOL_SOCKET, SO_NOSIGPIPE, &on, sizeof(on));
#endif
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
                    /* Build PG v3 StartupMessage packet */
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
                    uint32_t proto = htonl(196608u); /* 3.0 */
                    memcpy(pkt, &net_len, 4);
                    memcpy(pkt + 4, &proto, 4);
                    if (mulk_pg_safe_send(s, pkt, pos) > 0) {
                        struct timeval rtv = {0, 120000};
                        setsockopt(s, SOL_SOCKET, SO_RCVTIMEO, &rtv, sizeof(rtv));
                        uint8_t rbuf[64];
                        ssize_t rn = recv(s, rbuf, sizeof(rbuf), 0);
                        /* Accept only unauthenticated trust (R + auth_type == 0) or ReadyForQuery ('Z');
                         * fail closed when server demands SASL/SCRAM/MD5 password auth without credentials */
                        if (rn >= 9 && rbuf[0] == 'R') {
                            uint32_t auth_type = 0;
                            memcpy(&auth_type, rbuf + 5, 4);
                            if (ntohl(auth_type) == 0u) {
                                fd = s;
                                break;
                            }
                        } else if (rn > 0 && rbuf[0] == 'Z') {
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
    MulkPgConn* c = mulk_pg_slot(handle);
    return c ? c->tcp_live : false;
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
            if (mulk_pg_safe_send(c->sock_fd, msg, 5 + slen) <= 0) {
                close(c->sock_fd);
                c->sock_fd = -1;
                c->tcp_live = false;
                return -1;
            }
            uint8_t rbuf[512];
            ssize_t rn = recv(c->sock_fd, rbuf, sizeof(rbuf), 0);
            if (rn <= 0 || rbuf[0] == 'E') return -1; /* PG ErrorResponse or EOF */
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
        /* PG v3 Extended Query Protocol: Parse ($1, $2) + Bind + Execute + Sync (zero SQL injection) */
        const char* stmt = "INSERT INTO orders(ref, cents) VALUES($1, $2)";
        char cents_s[32];
        snprintf(cents_s, sizeof(cents_s), "%lld", (long long)cents);
        size_t slen = strlen(stmt) + 1u;
        size_t rlen = strlen(ref_id);
        size_t clen = strlen(cents_s);
        uint8_t wire[1024];
        size_t pos = 0u;
        if (1u + 4u + 1u + slen + 2u + 32u + rlen + clen < sizeof(wire)) {
            /* Parse 'P' */
            uint32_t plen = (uint32_t)(4u + 1u + slen + 2u);
            wire[pos++] = 'P';
            uint32_t nplen = htonl(plen);
            memcpy(wire + pos, &nplen, 4); pos += 4u;
            wire[pos++] = '\0';
            memcpy(wire + pos, stmt, slen); pos += slen;
            wire[pos++] = 0; wire[pos++] = 0;
            /* Bind 'B' */
            uint32_t blen = (uint32_t)(4u + 1u + 1u + 2u + 2u + (4u + rlen) + (4u + clen) + 2u);
            wire[pos++] = 'B';
            uint32_t nblen = htonl(blen);
            memcpy(wire + pos, &nblen, 4); pos += 4u;
            wire[pos++] = '\0';
            wire[pos++] = '\0';
            wire[pos++] = 0; wire[pos++] = 0; /* 0 param format codes (text) */
            wire[pos++] = 0; wire[pos++] = 2; /* 2 parameters */
            uint32_t l1 = htonl((uint32_t)rlen);
            memcpy(wire + pos, &l1, 4); pos += 4u;
            memcpy(wire + pos, ref_id, rlen); pos += rlen;
            uint32_t l2 = htonl((uint32_t)clen);
            memcpy(wire + pos, &l2, 4); pos += 4u;
            memcpy(wire + pos, cents_s, clen); pos += clen;
            wire[pos++] = 0; wire[pos++] = 0;
            /* Execute 'E' */
            wire[pos++] = 'E';
            uint32_t elen = htonl(9u);
            memcpy(wire + pos, &elen, 4); pos += 4u;
            wire[pos++] = '\0';
            memset(wire + pos, 0, 4); pos += 4u;
            /* Sync 'S' */
            wire[pos++] = 'S';
            uint32_t sy_len = htonl(4u);
            memcpy(wire + pos, &sy_len, 4); pos += 4u;

            if (mulk_pg_safe_send(c->sock_fd, wire, pos) > 0) {
                uint8_t rbuf[512];
                (void)recv(c->sock_fd, rbuf, sizeof(rbuf), 0);
            } else {
                close(c->sock_fd);
                c->sock_fd = -1;
                c->tcp_live = false;
            }
        }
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
        (void)mulk_pg_safe_send(c->sock_fd, term, 5);
        close(c->sock_fd);
    }
    c->active = false;
    c->tcp_live = false;
    c->sock_fd = -1;
    return 1;
}

#endif // MULK_PG_RT_H
