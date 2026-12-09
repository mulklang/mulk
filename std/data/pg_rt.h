// std/data/pg_rt.h
// Zero-heap PostgreSQL Wire Protocol v3 client: SCRAM-SHA-256 auth, Extended Query, DataRow decoding & ledger fallback
#ifndef MULK_PG_RT_H
#define MULK_PG_RT_H

#include "std/crypto/sha256_rt.h"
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
#define MULK_PG_UNUSED __attribute__((unused))
#else
#define MULK_PG_UNUSED
#endif

#define MULK_PG_MAX_CONNS 4
#define MULK_PG_MAX_ROWS 64
#define MULK_PG_MAX_RES_ROWS 32
#define MULK_PG_MAX_RES_COLS 8
#define MULK_PG_CELL_CAP 128

typedef struct MulkPgRow {
    bool committed;
    int64_t tx_id;
    char ref[64];
    int64_t cents;
} MulkPgRow;

typedef struct MulkPgConn {
    bool active;
    bool tcp_live;
    bool tls_live;
    bool in_tx;
    int sock_fd;
    int tls_mode;
    char tls_ca[256];
    MulkTlsCtx* tls_ctx;
    MulkTlsConn* tls_conn;
    char host[64];
    int port;
    char db[48];
    char user[48];
    char password[64];
    int64_t next_tx;
    MulkPgRow rows[MULK_PG_MAX_ROWS];
    size_t row_count;
    size_t res_rows;
    size_t res_cols;
    char res_col_names[MULK_PG_MAX_RES_COLS][48];
    char res_cells[MULK_PG_MAX_RES_ROWS][MULK_PG_MAX_RES_COLS][MULK_PG_CELL_CAP];
} MulkPgConn;

static MulkPgConn mulk_pg_pool[MULK_PG_MAX_CONNS];

MULK_PG_UNUSED static inline bool mulk_pg_parse_url_auth(
    const char* url,
    bool* force_memory,
    char* host,
    size_t host_cap,
    int* port,
    char* db,
    size_t db_cap,
    char* user,
    size_t user_cap,
    char* password,
    size_t password_cap
) {
    *force_memory = false;
    snprintf(host, host_cap, "127.0.0.1");
    *port = 5432;
    snprintf(db, db_cap, "mulk");
    snprintf(user, user_cap, "postgres");
    if (password && password_cap > 0) password[0] = '\0';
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
        if (ucol && password && password_cap > 0) {
            size_t plen = (size_t)(at - (ucol + 1));
            if (plen >= password_cap) plen = password_cap - 1u;
            memcpy(password, ucol + 1, plen);
            password[plen] = '\0';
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
    char ignored[64];
    return mulk_pg_parse_url_auth(url, force_memory, host, host_cap, port, db, db_cap, user, user_cap, ignored, sizeof(ignored));
}

static inline ssize_t mulk_pg_stream_send(int fd, MulkTlsConn* tls, const void* buf, size_t len) {
    if (tls) return mulk_tls_write_all_conn(tls, buf, len);
#ifdef MSG_NOSIGNAL
    return send(fd, buf, len, MSG_NOSIGNAL);
#else
    return send(fd, buf, len, 0);
#endif
}

static inline ssize_t mulk_pg_safe_send(int fd, const void* buf, size_t len) {
    return mulk_pg_stream_send(fd, NULL, buf, len);
}

static inline bool mulk_pg_stream_recv_exact(int fd, MulkTlsConn* tls, uint8_t* buf, size_t need) {
    size_t got = 0;
    while (got < need) {
        ssize_t n = tls ? mulk_tls_read_conn(tls, buf + got, need - got) : recv(fd, buf + got, need - got, 0);
        if (n <= 0) return false;
        got += (size_t)n;
    }
    return true;
}

static inline bool mulk_pg_recv_exact(int fd, uint8_t* buf, size_t need) {
    return mulk_pg_stream_recv_exact(fd, NULL, buf, need);
}

static inline int mulk_pg_read_msg_tls(int fd, MulkTlsConn* tls, uint8_t* tag, uint8_t* payload, size_t cap, size_t* out_len) {
    uint8_t hdr[5];
    if (!mulk_pg_stream_recv_exact(fd, tls, hdr, 5)) return -1;
    *tag = hdr[0];
    uint32_t mlen = 0;
    memcpy(&mlen, hdr + 1, 4);
    mlen = ntohl(mlen);
    if (mlen < 4u) return -1;
    size_t plen = (size_t)(mlen - 4u);
    if (plen <= cap) {
        if (plen > 0 && !mulk_pg_stream_recv_exact(fd, tls, payload, plen)) return -1;
        *out_len = plen;
        return 0;
    }
    if (!mulk_pg_stream_recv_exact(fd, tls, payload, cap)) return -1;
    size_t rem = plen - cap;
    uint8_t sink[256];
    while (rem > 0) {
        size_t chunk = rem > sizeof(sink) ? sizeof(sink) : rem;
        if (!mulk_pg_stream_recv_exact(fd, tls, sink, chunk)) return -1;
        rem -= chunk;
    }
    *out_len = cap;
    return 0;
}

static inline int mulk_pg_read_msg(int fd, uint8_t* tag, uint8_t* payload, size_t cap, size_t* out_len) {
    return mulk_pg_read_msg_tls(fd, NULL, tag, payload, cap, out_len);
}

static inline size_t mulk_pg_b64_encode(const uint8_t* in, size_t len, char* out, size_t cap) {
    static const char B64[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    size_t pos = 0;
    for (size_t i = 0; i < len; i += 3u) {
        uint32_t b0 = in[i];
        uint32_t b1 = (i + 1u < len) ? in[i + 1u] : 0u;
        uint32_t b2 = (i + 2u < len) ? in[i + 2u] : 0u;
        uint32_t v = (b0 << 16) | (b1 << 8) | b2;
        if (pos + 4u >= cap) break;
        out[pos++] = B64[(v >> 18) & 0x3fu];
        out[pos++] = B64[(v >> 12) & 0x3fu];
        out[pos++] = (i + 1u < len) ? B64[(v >> 6) & 0x3fu] : '=';
        out[pos++] = (i + 2u < len) ? B64[v & 0x3fu] : '=';
    }
    out[pos] = '\0';
    return pos;
}

static inline void mulk_pg_pbkdf2_sha256(
    const char* pass, const uint8_t* salt, size_t salt_len, uint32_t iters, uint8_t out[32]
) {
    size_t plen = strlen(pass);
    uint8_t sbuf[128];
    if (salt_len + 4u > sizeof(sbuf)) salt_len = sizeof(sbuf) - 4u;
    if (salt_len > 0) memcpy(sbuf, salt, salt_len);
    sbuf[salt_len + 0] = 0;
    sbuf[salt_len + 1] = 0;
    sbuf[salt_len + 2] = 0;
    sbuf[salt_len + 3] = 1;

    uint8_t u[32];
    mulk_hmac_sha256((const uint8_t*)pass, plen, sbuf, salt_len + 4u, u);
    memcpy(out, u, 32);
    for (uint32_t i = 1; i < iters; ++i) {
        uint8_t next[32];
        mulk_hmac_sha256((const uint8_t*)pass, plen, u, 32u, next);
        for (int j = 0; j < 32; ++j) {
            u[j] = next[j];
            out[j] ^= next[j];
        }
    }
}

static inline bool mulk_pg_scram_sha256_tls(
    int fd, MulkTlsConn* tls, const char* user, const char* pass, const uint8_t* init_payload, size_t init_len
) {
    if (!pass || !*pass) return false;
    /* Confirm server offered SCRAM-SHA-256 */
    bool has_scram = false;
    size_t scan = 4u;
    while (scan < init_len && init_payload[scan] != '\0') {
        const char* mech = (const char*)(init_payload + scan);
        if (strcmp(mech, "SCRAM-SHA-256") == 0) has_scram = true;
        scan += strlen(mech) + 1u;
    }
    if (!has_scram) return false;

    /* Generate client nonce from OS entropy */
    uint8_t rnd[18];
    memset(rnd, 0x42, sizeof(rnd));
    int ufd = open("/dev/urandom", O_RDONLY);
    if (ufd >= 0) {
        ssize_t rn = read(ufd, rnd, sizeof(rnd));
        (void)rn;
        close(ufd);
    }
    char cnonce[40];
    mulk_pg_b64_encode(rnd, sizeof(rnd), cnonce, sizeof(cnonce));

    char client_first_bare[160];
    snprintf(client_first_bare, sizeof(client_first_bare), "n=%s,r=%s", user && *user ? user : "", cnonce);
    char client_first[180];
    snprintf(client_first, sizeof(client_first), "n,,%s", client_first_bare);

    /* Send SASLInitialResponse ('p') */
    const char* mech_name = "SCRAM-SHA-256";
    size_t mlen = strlen(mech_name) + 1u;
    size_t cflen = strlen(client_first);
    uint8_t pkt[256];
    if (1u + 4u + mlen + 4u + cflen > sizeof(pkt)) return false;
    size_t pos = 0;
    pkt[pos++] = 'p';
    uint32_t total_l = htonl((uint32_t)(4u + mlen + 4u + cflen));
    memcpy(pkt + pos, &total_l, 4); pos += 4u;
    memcpy(pkt + pos, mech_name, mlen); pos += mlen;
    uint32_t cf_net = htonl((uint32_t)cflen);
    memcpy(pkt + pos, &cf_net, 4); pos += 4u;
    memcpy(pkt + pos, client_first, cflen); pos += cflen;
    if (mulk_pg_stream_send(fd, tls, pkt, pos) <= 0) return false;

    /* Receive AuthenticationSASLContinue (auth_type == 11) */
    uint8_t tag = 0;
    uint8_t buf[512];
    size_t blen = 0;
    if (mulk_pg_read_msg_tls(fd, tls, &tag, buf, sizeof(buf) - 1u, &blen) != 0 || tag != 'R' || blen < 5u) return false;
    uint32_t atype = 0;
    memcpy(&atype, buf, 4);
    if (ntohl(atype) != 11u) return false;

    size_t sflen = blen - 4u;
    if (sflen >= sizeof(buf) - 4u) return false;
    char server_first[384];
    if (sflen >= sizeof(server_first)) return false;
    memcpy(server_first, buf + 4, sflen);
    server_first[sflen] = '\0';

    char snonce[128] = {0};
    char salt_b64[128] = {0};
    uint32_t iters = 0;
    char sf_copy[384];
    snprintf(sf_copy, sizeof(sf_copy), "%s", server_first);
    char* saveptr = NULL;
    for (char* tok = strtok_r(sf_copy, ",", &saveptr); tok; tok = strtok_r(NULL, ",", &saveptr)) {
        if (strncmp(tok, "r=", 2) == 0) snprintf(snonce, sizeof(snonce), "%s", tok + 2);
        else if (strncmp(tok, "s=", 2) == 0) snprintf(salt_b64, sizeof(salt_b64), "%s", tok + 2);
        else if (strncmp(tok, "i=", 2) == 0) iters = (uint32_t)strtoul(tok + 2, NULL, 10);
    }
    if (strncmp(snonce, cnonce, strlen(cnonce)) != 0 || iters < 1u || !*salt_b64) return false;

    uint8_t salt[64];
    int64_t salt_len = mulk_b64url_decode(salt_b64, strlen(salt_b64), salt, sizeof(salt));
    if (salt_len <= 0) return false;

    uint8_t salted_pw[32];
    mulk_pg_pbkdf2_sha256(pass, salt, (size_t)salt_len, iters, salted_pw);

    uint8_t client_key[32], stored_key[32], server_key[32];
    mulk_hmac_sha256(salted_pw, 32u, (const uint8_t*)"Client Key", 10u, client_key);
    mulk_sha256(client_key, 32u, stored_key);
    mulk_hmac_sha256(salted_pw, 32u, (const uint8_t*)"Server Key", 10u, server_key);

    char client_final_wo_proof[180];
    snprintf(client_final_wo_proof, sizeof(client_final_wo_proof), "c=biws,r=%s", snonce);

    char auth_msg[768];
    snprintf(auth_msg, sizeof(auth_msg), "%s,%s,%s", client_first_bare, server_first, client_final_wo_proof);
    size_t auth_len = strlen(auth_msg);

    uint8_t client_sig[32], client_proof[32], expected_server_sig[32];
    mulk_hmac_sha256(stored_key, 32u, (const uint8_t*)auth_msg, auth_len, client_sig);
    for (int i = 0; i < 32; ++i) client_proof[i] = client_key[i] ^ client_sig[i];
    mulk_hmac_sha256(server_key, 32u, (const uint8_t*)auth_msg, auth_len, expected_server_sig);

    char proof_b64[64];
    mulk_pg_b64_encode(client_proof, 32u, proof_b64, sizeof(proof_b64));
    char client_final[280];
    snprintf(client_final, sizeof(client_final), "%s,p=%s", client_final_wo_proof, proof_b64);
    size_t fin_len = strlen(client_final);

    uint8_t fpkt[300];
    fpkt[0] = 'p';
    uint32_t fl_net = htonl((uint32_t)(4u + fin_len));
    memcpy(fpkt + 1, &fl_net, 4);
    memcpy(fpkt + 5, client_final, fin_len);
    if (mulk_pg_stream_send(fd, tls, fpkt, 5u + fin_len) <= 0) return false;

    /* Expect AuthenticationSASLFinal (auth_type == 12) + verify ServerSignature */
    bool server_verified = false;
    for (int step = 0; step < 6; ++step) {
        if (mulk_pg_read_msg_tls(fd, tls, &tag, buf, sizeof(buf) - 1u, &blen) != 0) return false;
        if (tag == 'E') return false;
        if (tag == 'R' && blen >= 4u) {
            uint32_t rt = 0;
            memcpy(&rt, buf, 4);
            rt = ntohl(rt);
            if (rt == 12u) {
                char sfin[128];
                size_t fl = blen - 4u;
                if (fl >= sizeof(sfin)) fl = sizeof(sfin) - 1u;
                memcpy(sfin, buf + 4, fl);
                sfin[fl] = '\0';
                if (strncmp(sfin, "v=", 2) == 0) {
                    uint8_t got_sig[64];
                    int64_t gl = mulk_b64url_decode(sfin + 2, strlen(sfin + 2), got_sig, sizeof(got_sig));
                    if (gl == 32 && mulk_ct_memeq(got_sig, expected_server_sig, 32u)) {
                        server_verified = true;
                    }
                }
            }
        } else if (tag == 'Z') {
            return server_verified;
        }
    }
    return server_verified;
}

static inline bool mulk_pg_scram_sha256(
    int fd, const char* user, const char* pass, const uint8_t* init_payload, size_t init_len
) {
    return mulk_pg_scram_sha256_tls(fd, NULL, user, pass, init_payload, init_len);
}

MULK_PG_UNUSED static inline void mulk_pg_parse_tls_opts(
    const char* url, int* out_mode, char* out_ca, size_t ca_cap
) {
    *out_mode = 0;
    if (out_ca && ca_cap > 0u) out_ca[0] = '\0';
    if (!url || strncmp(url, "memory://", 9) == 0) return;
    char mode[32];
    if (mulk_tls_url_param(url, "sslmode", mode, sizeof(mode))) {
        if (strcmp(mode, "verify-full") == 0 || strcmp(mode, "verify-ca") == 0) *out_mode = 2;
        else if (strcmp(mode, "require") == 0) *out_mode = 1;
        else if (strcmp(mode, "disable") == 0) *out_mode = 0;
    } else if (mulk_tls_url_param(url, "ssl", mode, sizeof(mode)) && strcmp(mode, "true") == 0) {
        *out_mode = 1;
    }
    if (out_ca && ca_cap > 0u) {
        (void)mulk_tls_url_param(url, "sslrootcert", out_ca, ca_cap);
    }
}

MULK_PG_UNUSED static inline int mulk_pg_try_startup_tcp_auth_tls(
    const char* host, int port, const char* user, const char* password, const char* db,
    int tls_mode, const char* tls_ca, MulkTlsCtx** out_ctx, MulkTlsConn** out_conn
) {
    if (out_ctx) *out_ctx = NULL;
    if (out_conn) *out_conn = NULL;
    struct sockaddr_in direct_v4;
    struct addrinfo direct_ai;
    struct addrinfo* res = NULL;
    bool used_gai = false;
    memset(&direct_v4, 0, sizeof(direct_v4));
    memset(&direct_ai, 0, sizeof(direct_ai));
    if (host && inet_pton(AF_INET, host, &direct_v4.sin_addr) == 1) {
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
                    struct timeval rtv = {0, 300000};
                    setsockopt(s, SOL_SOCKET, SO_RCVTIMEO, &rtv, sizeof(rtv));
                    setsockopt(s, SOL_SOCKET, SO_SNDTIMEO, &rtv, sizeof(rtv));

                    MulkTlsCtx* tctx = NULL;
                    MulkTlsConn* tconn = NULL;
                    bool tls_failed = false;
                    if (tls_mode > 0) {
                        uint8_t sslreq[8] = { 0, 0, 0, 8, 0x04, 0xd2, 0x16, 0x2f };
                        uint8_t reply = 0;
                        if (mulk_pg_safe_send(s, sslreq, sizeof(sslreq)) != 8 ||
                            !mulk_pg_recv_exact(s, &reply, 1) ||
                            reply != 'S') {
                            tls_failed = true;
                        } else {
                            tctx = mulk_tls_client_ctx_new(tls_mode >= 2, (tls_ca && tls_ca[0]) ? tls_ca : NULL, NULL, 0);
                            tconn = tctx ? mulk_tls_connect_fd(tctx, s, host) : NULL;
                            if (!tconn) {
                                if (tctx) mulk_tls_ctx_free(tctx);
                                tctx = NULL;
                                tls_failed = true;
                            }
                        }
                    }

                    if (!tls_failed) {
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
                        if (mulk_pg_stream_send(s, tconn, pkt, pos) > 0) {
                            uint8_t tag = 0;
                            uint8_t rbuf[512];
                            size_t rlen = 0;
                            if (mulk_pg_read_msg_tls(s, tconn, &tag, rbuf, sizeof(rbuf), &rlen) == 0) {
                                if (tag == 'Z') {
                                    fd = s;
                                    if (out_ctx) *out_ctx = tctx;
                                    if (out_conn) *out_conn = tconn;
                                    break;
                                } else if (tag == 'R' && rlen >= 4u) {
                                    uint32_t auth_type = 0;
                                    memcpy(&auth_type, rbuf, 4);
                                    auth_type = ntohl(auth_type);
                                    if (auth_type == 0u) {
                                        fd = s;
                                        if (out_ctx) *out_ctx = tctx;
                                        if (out_conn) *out_conn = tconn;
                                        break;
                                    } else if (auth_type == 10u) {
                                        if (mulk_pg_scram_sha256_tls(s, tconn, user, password, rbuf, rlen)) {
                                            fd = s;
                                            if (out_ctx) *out_ctx = tctx;
                                            if (out_conn) *out_conn = tconn;
                                            break;
                                        }
                                    } else if (auth_type == 3u && password && *password) {
                                        size_t pw_len = strlen(password) + 1u;
                                        if (5u + pw_len <= 128u) {
                                            uint8_t pp[128];
                                            pp[0] = 'p';
                                            uint32_t pl = htonl((uint32_t)(4u + pw_len));
                                            memcpy(pp + 1, &pl, 4);
                                            memcpy(pp + 5, password, pw_len);
                                            if (mulk_pg_stream_send(s, tconn, pp, 5u + pw_len) > 0) {
                                                for (int step = 0; step < 4; ++step) {
                                                    if (mulk_pg_read_msg_tls(s, tconn, &tag, rbuf, sizeof(rbuf), &rlen) != 0 || tag == 'E') break;
                                                    if (tag == 'Z') {
                                                        fd = s;
                                                        if (out_ctx) *out_ctx = tctx;
                                                        if (out_conn) *out_conn = tconn;
                                                        break;
                                                    }
                                                }
                                                if (fd >= 0) break;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if (tconn) mulk_tls_close_conn(tconn);
                    if (tctx) mulk_tls_ctx_free(tctx);
                }
            }
        }
        close(s);
    }
    if (used_gai && res) freeaddrinfo(res);
    return fd;
}

MULK_PG_UNUSED static inline int mulk_pg_try_startup_tcp_auth(
    const char* host, int port, const char* user, const char* password, const char* db
) {
    return mulk_pg_try_startup_tcp_auth_tls(host, port, user, password, db, 0, NULL, NULL, NULL);
}

MULK_PG_UNUSED static inline int mulk_pg_try_startup_tcp(const char* host, int port, const char* user, const char* db) {
    return mulk_pg_try_startup_tcp_auth(host, port, user, "", db);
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
    mulk_pg_parse_url_auth(url, &force_mem, c->host, sizeof(c->host), &c->port, c->db, sizeof(c->db), c->user, sizeof(c->user), c->password, sizeof(c->password));
    mulk_pg_parse_tls_opts(url, &c->tls_mode, c->tls_ca, sizeof(c->tls_ca));
    if (!force_mem) {
        int fd = mulk_pg_try_startup_tcp_auth_tls(
            c->host, c->port, c->user, c->password, c->db,
            c->tls_mode, c->tls_ca, &c->tls_ctx, &c->tls_conn
        );
        if (fd >= 0) {
            c->sock_fd = fd;
            c->tcp_live = true;
            c->tls_live = (c->tls_conn != NULL);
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
    mulk_pg_parse_url_auth(url, &force_mem, c->host, sizeof(c->host), &c->port, c->db, sizeof(c->db), c->user, sizeof(c->user), c->password, sizeof(c->password));
    mulk_pg_parse_tls_opts(url, &c->tls_mode, c->tls_ca, sizeof(c->tls_ca));
    if (force_mem) {
        c->active = true;
        return (int64_t)(slot + 1);
    }
    int fd = mulk_pg_try_startup_tcp_auth_tls(
        c->host, c->port, c->user, c->password, c->db,
        c->tls_mode, c->tls_ca, &c->tls_ctx, &c->tls_conn
    );
    if (fd < 0) return -1;
    c->active = true;
    c->sock_fd = fd;
    c->tcp_live = true;
    c->tls_live = (c->tls_conn != NULL);
    return (int64_t)(slot + 1);
}

MULK_PG_UNUSED static inline bool mulk_pg_is_tcp_live(int64_t handle) {
    MulkPgConn* c = mulk_pg_slot(handle);
    return c ? c->tcp_live : false;
}

static inline void mulk_pg_parse_row_desc(MulkPgConn* c, const uint8_t* p, size_t len) {
    if (len < 2u) return;
    uint16_t ncols = 0;
    memcpy(&ncols, p, 2);
    ncols = ntohs(ncols);
    size_t off = 2u;
    size_t col_idx = 0;
    for (uint16_t i = 0; i < ncols && off < len; ++i) {
        const char* cname = (const char*)(p + off);
        size_t nlen = strnlen(cname, len - off);
        if (col_idx < MULK_PG_MAX_RES_COLS) {
            size_t cp = nlen < sizeof(c->res_col_names[0]) - 1u ? nlen : sizeof(c->res_col_names[0]) - 1u;
            memcpy(c->res_col_names[col_idx], cname, cp);
            c->res_col_names[col_idx][cp] = '\0';
            ++col_idx;
        }
        off += nlen + 1u + 18u; /* col name + NUL + 18 bytes field metadata */
    }
    c->res_cols = col_idx;
}

static inline void mulk_pg_parse_data_row(MulkPgConn* c, const uint8_t* p, size_t len) {
    if (len < 2u || c->res_rows >= MULK_PG_MAX_RES_ROWS) return;
    uint16_t ncols = 0;
    memcpy(&ncols, p, 2);
    ncols = ntohs(ncols);
    if (c->res_cols == 0 && ncols > 0) {
        c->res_cols = ncols < MULK_PG_MAX_RES_COLS ? ncols : MULK_PG_MAX_RES_COLS;
    }
    size_t off = 2u;
    size_t r = c->res_rows++;
    for (uint16_t i = 0; i < ncols && off + 4u <= len; ++i) {
        int32_t flen_net = 0;
        memcpy(&flen_net, p + off, 4);
        int32_t flen = (int32_t)ntohl((uint32_t)flen_net);
        off += 4u;
        if (flen < 0) {
            if (i < MULK_PG_MAX_RES_COLS) c->res_cells[r][i][0] = '\0';
            continue;
        }
        size_t ulen = (size_t)flen;
        if (off + ulen > len) ulen = len - off;
        if (i < MULK_PG_MAX_RES_COLS) {
            size_t cp = ulen < (MULK_PG_CELL_CAP - 1u) ? ulen : (MULK_PG_CELL_CAP - 1u);
            memcpy(c->res_cells[r][i], p + off, cp);
            c->res_cells[r][i][cp] = '\0';
        }
        off += (size_t)flen;
    }
}

MULK_PG_UNUSED static inline int64_t mulk_pg_query(int64_t handle, const char* sql) {
    MulkPgConn* c = mulk_pg_slot(handle);
    if (!c || !sql) return -1;
    c->res_rows = 0;
    c->res_cols = 0;
    if (c->tcp_live) {
        size_t slen = strlen(sql) + 1u;
        uint8_t msg[1024];
        if (5u + slen > sizeof(msg)) return -1;
        msg[0] = 'Q';
        uint32_t net_len = htonl((uint32_t)(4u + slen));
        memcpy(msg + 1, &net_len, 4);
        memcpy(msg + 5, sql, slen);
        if (mulk_pg_stream_send(c->sock_fd, c->tls_conn, msg, 5u + slen) <= 0) {
            if (c->tls_conn) { mulk_tls_close_conn(c->tls_conn); c->tls_conn = NULL; }
            close(c->sock_fd);
            c->sock_fd = -1;
            c->tcp_live = false;
            c->tls_live = false;
            return -1;
        }
        uint8_t tag = 0;
        uint8_t rbuf[2048];
        size_t rlen = 0;
        for (int iter = 0; iter < 128; ++iter) {
            if (mulk_pg_read_msg_tls(c->sock_fd, c->tls_conn, &tag, rbuf, sizeof(rbuf), &rlen) != 0) return -1;
            if (tag == 'T') {
                mulk_pg_parse_row_desc(c, rbuf, rlen);
            } else if (tag == 'D') {
                mulk_pg_parse_data_row(c, rbuf, rlen);
            } else if (tag == 'E') {
                return -1;
            } else if (tag == 'Z') {
                return (int64_t)c->res_rows;
            }
        }
        return (int64_t)c->res_rows;
    }
    /* Local memory fallback hydration for SELECT ledger queries */
    c->res_cols = 3;
    snprintf(c->res_col_names[0], sizeof(c->res_col_names[0]), "tx_id");
    snprintf(c->res_col_names[1], sizeof(c->res_col_names[1]), "ref");
    snprintf(c->res_col_names[2], sizeof(c->res_col_names[2]), "cents");
    for (size_t i = 0; i < c->row_count && c->res_rows < MULK_PG_MAX_RES_ROWS; ++i) {
        if (!c->rows[i].committed) continue;
        size_t r = c->res_rows++;
        snprintf(c->res_cells[r][0], MULK_PG_CELL_CAP, "%lld", (long long)c->rows[i].tx_id);
        snprintf(c->res_cells[r][1], MULK_PG_CELL_CAP, "%s", c->rows[i].ref);
        snprintf(c->res_cells[r][2], MULK_PG_CELL_CAP, "%lld", (long long)c->rows[i].cents);
    }
    return (int64_t)c->res_rows;
}

MULK_PG_UNUSED static inline int64_t mulk_pg_row_count(int64_t handle) {
    MulkPgConn* c = mulk_pg_slot(handle);
    return c ? (int64_t)c->res_rows : 0;
}

MULK_PG_UNUSED static inline int64_t mulk_pg_col_count(int64_t handle) {
    MulkPgConn* c = mulk_pg_slot(handle);
    return c ? (int64_t)c->res_cols : 0;
}

MULK_PG_UNUSED static inline const char* mulk_pg_cell_str(int64_t handle, int64_t row, int64_t col) {
    MulkPgConn* c = mulk_pg_slot(handle);
    if (!c || row < 0 || col < 0 || (size_t)row >= c->res_rows || (size_t)col >= c->res_cols) return "";
    return c->res_cells[(size_t)row][(size_t)col];
}

MULK_PG_UNUSED static inline int64_t mulk_pg_cell_i64(int64_t handle, int64_t row, int64_t col) {
    const char* s = mulk_pg_cell_str(handle, row, col);
    if (!s || !*s) return 0;
    return (int64_t)strtoll(s, NULL, 10);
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
            if (mulk_pg_stream_send(c->sock_fd, c->tls_conn, msg, 5 + slen) <= 0) {
                if (c->tls_conn) { mulk_tls_close_conn(c->tls_conn); c->tls_conn = NULL; }
                close(c->sock_fd);
                c->sock_fd = -1;
                c->tcp_live = false;
                c->tls_live = false;
                return -1;
            }
            uint8_t tag = 0;
            uint8_t rbuf[512];
            size_t rlen = 0;
            for (int iter = 0; iter < 32; ++iter) {
                if (mulk_pg_read_msg_tls(c->sock_fd, c->tls_conn, &tag, rbuf, sizeof(rbuf), &rlen) != 0 || tag == 'E') return -1;
                if (tag == 'Z') break;
            }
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
            uint32_t plen = (uint32_t)(4u + 1u + slen + 2u);
            wire[pos++] = 'P';
            uint32_t nplen = htonl(plen);
            memcpy(wire + pos, &nplen, 4); pos += 4u;
            wire[pos++] = '\0';
            memcpy(wire + pos, stmt, slen); pos += slen;
            wire[pos++] = 0; wire[pos++] = 0;
            uint32_t blen = (uint32_t)(4u + 1u + 1u + 2u + 2u + (4u + rlen) + (4u + clen) + 2u);
            wire[pos++] = 'B';
            uint32_t nblen = htonl(blen);
            memcpy(wire + pos, &nblen, 4); pos += 4u;
            wire[pos++] = '\0';
            wire[pos++] = '\0';
            wire[pos++] = 0; wire[pos++] = 0;
            wire[pos++] = 0; wire[pos++] = 2;
            uint32_t l1 = htonl((uint32_t)rlen);
            memcpy(wire + pos, &l1, 4); pos += 4u;
            memcpy(wire + pos, ref_id, rlen); pos += rlen;
            uint32_t l2 = htonl((uint32_t)clen);
            memcpy(wire + pos, &l2, 4); pos += 4u;
            memcpy(wire + pos, cents_s, clen); pos += clen;
            wire[pos++] = 0; wire[pos++] = 0;
            wire[pos++] = 'E';
            uint32_t elen = htonl(9u);
            memcpy(wire + pos, &elen, 4); pos += 4u;
            wire[pos++] = '\0';
            memset(wire + pos, 0, 4); pos += 4u;
            wire[pos++] = 'S';
            uint32_t sy_len = htonl(4u);
            memcpy(wire + pos, &sy_len, 4); pos += 4u;

            if (mulk_pg_stream_send(c->sock_fd, c->tls_conn, wire, pos) > 0) {
                uint8_t tag = 0;
                uint8_t rbuf[512];
                size_t rl = 0;
                for (int step = 0; step < 16; ++step) {
                    if (mulk_pg_read_msg_tls(c->sock_fd, c->tls_conn, &tag, rbuf, sizeof(rbuf), &rl) != 0) break;
                    if (tag == 'Z' || tag == 'E') break;
                }
            } else {
                if (c->tls_conn) { mulk_tls_close_conn(c->tls_conn); c->tls_conn = NULL; }
                close(c->sock_fd);
                c->sock_fd = -1;
                c->tcp_live = false;
                c->tls_live = false;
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
        (void)mulk_pg_stream_send(c->sock_fd, c->tls_conn, term, 5);
        if (c->tls_conn) {
            mulk_tls_close_conn(c->tls_conn);
            c->tls_conn = NULL;
        }
        close(c->sock_fd);
    }
    if (c->tls_ctx) {
        mulk_tls_ctx_free(c->tls_ctx);
        c->tls_ctx = NULL;
    }
    c->active = false;
    c->tcp_live = false;
    c->tls_live = false;
    c->sock_fd = -1;
    return 1;
}

static inline int mulk_pg_safe_ident(const char* s) {
    if (!s || !s[0]) return 0;
    for (size_t i = 0; s[i]; ++i) {
        char ch = s[i];
        if (!((ch >= 'a' && ch <= 'z') || (ch >= 'A' && ch <= 'Z') ||
              (ch >= '0' && ch <= '9') || ch == '_')) return 0;
    }
    return 1;
}

static inline int mulk_pg_safe_vec_lit(const char* s) {
    if (!s || !s[0]) return 0;
    for (size_t i = 0; s[i]; ++i) {
        char ch = s[i];
        if (!((ch >= '0' && ch <= '9') || ch == '[' || ch == ']' ||
              ch == ',' || ch == '.' || ch == '-' || ch == '+' ||
              ch == 'e' || ch == 'E' || ch == ' ')) return 0;
    }
    return 1;
}

MULK_PG_UNUSED static inline int64_t mulk_pg_vector_search(
    int64_t handle, const char* table, const char* emb_col,
    const char* id_col, const char* vec_literal, int64_t limit_k
) {
    if (!mulk_pg_safe_ident(table) || !mulk_pg_safe_ident(emb_col) ||
        !mulk_pg_safe_ident(id_col) || !mulk_pg_safe_vec_lit(vec_literal)) {
        return -1;
    }
    int64_t k = (limit_k <= 0) ? 5 : (limit_k > 100 ? 100 : limit_k);
    char sql[8192];
    int n = snprintf(
        sql, sizeof(sql),
        "SELECT %s, 1 - (%s <=> '%s'::vector) AS score FROM %s ORDER BY %s <=> '%s'::vector LIMIT %lld",
        id_col, emb_col, vec_literal, table, emb_col, vec_literal, (long long)k
    );
    if (n <= 0 || (size_t)n >= sizeof(sql)) return -1;
    return mulk_pg_query(handle, sql);
}

#endif // MULK_PG_RT_H
