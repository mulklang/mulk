// std/data/nosql_rt.h
// Zero-heap Non-SQL Database Runtimes:
// 1. MongoDB Wire Protocol (`OP_MSG` 2013 + binary BSON encoder) + Document Collection Engine
// 2. Amazon DynamoDB PK+SK Table Engine + Conditional Writes + Streams + AWS SigV4 HMAC-SHA256
#ifndef MULK_NOSQL_RT_H
#define MULK_NOSQL_RT_H

#if defined(__linux__)
#ifndef _DEFAULT_SOURCE
#define _DEFAULT_SOURCE 1
#endif
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif
#endif

#include "std/core/win_posix_compat.h"
#include "std/crypto/sha256_rt.h"
#include "std/net/tls_rt.h"
#include "std/net/http_client_rt.h"
#include <errno.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_NOSQL_UNUSED __attribute__((unused))
#else
#define MULK_NOSQL_UNUSED
#endif

enum { MULK_NOSQL_RET_SLOTS = 32 };
MULK_NOSQL_UNUSED static char mulk_nosql_slots[MULK_NOSQL_RET_SLOTS][2048];
MULK_NOSQL_UNUSED static size_t mulk_nosql_slot_idx = 0;

static inline char* mulk_nosql_next_slot(void) {
    size_t idx = __atomic_fetch_add(&mulk_nosql_slot_idx, 1u, __ATOMIC_RELAXED) % MULK_NOSQL_RET_SLOTS;
    char* s = mulk_nosql_slots[idx];
    s[0] = '\0';
    return s;
}

static inline int mulk_nosql_hex_nibble(char c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

/* Parse a simple JSON string/int field value `"field":"val"` or `"field":123` into out */
static inline int mulk_nosql_json_get(const char* json, const char* key, char* out, size_t cap) {
    if (!json || !key || !key[0] || !out || cap == 0) return 0;
    out[0] = '\0';
    char pat[128];
    snprintf(pat, sizeof(pat), "\"%s\"", key);
    const char* p = strstr(json, pat);
    if (!p) return 0;
    p += strlen(pat);
    while (*p == ' ' || *p == '\t' || *p == ':') p++;
    if (*p == '"') {
        p++;
        size_t w = 0;
        while (*p && *p != '"' && w + 1u < cap) {
            if (*p == '\\' && p[1]) {
                p++;
            }
            out[w++] = *p++;
        }
        out[w] = '\0';
        return 1;
    }
    size_t w = 0;
    while (*p && *p != ',' && *p != '}' && *p != ' ' && w + 1u < cap) {
        out[w++] = *p++;
    }
    out[w] = '\0';
    return w > 0 ? 1 : 0;
}

/* ============================================================================
 * 1. MongoDB Wire Protocol (BSON + OP_MSG 2013) & Zero-Heap Collection Store
 * ============================================================================ */

enum { MULK_MONGO_MAX_CONNS = 8, MULK_MONGO_MAX_DOCS = 128 };

typedef struct {
    int in_use;
    char collection[64];
    char id[128];
    int64_t version;
    char doc_json[768];
} MulkMongoDoc;

typedef struct {
    int open;
    int tcp_live;
    int tls_live;
    int sock_fd;
    MulkTlsCtx* tls_ctx;
    MulkTlsConn* tls_conn;
    char db_name[64];
    char index_cols[8][64];
    size_t index_count;
    MulkMongoDoc docs[MULK_MONGO_MAX_DOCS];
    size_t next_req_id;
} MulkMongoConn;

MULK_NOSQL_UNUSED static MulkMongoConn mulk_mongo_conns[MULK_MONGO_MAX_CONNS];

static inline int mulk_mongo_write_le32(uint8_t* dst, uint32_t v) {
    dst[0] = (uint8_t)(v & 0xFFu);
    dst[1] = (uint8_t)((v >> 8) & 0xFFu);
    dst[2] = (uint8_t)((v >> 16) & 0xFFu);
    dst[3] = (uint8_t)((v >> 24) & 0xFFu);
    return 4;
}

static inline uint32_t mulk_mongo_read_le32(const uint8_t* p) {
    return (uint32_t)p[0] | ((uint32_t)p[1] << 8) | ((uint32_t)p[2] << 16) | ((uint32_t)p[3] << 24);
}

static inline int64_t mulk_mongo_read_le64(const uint8_t* p) {
    uint64_t u = (uint64_t)p[0] | ((uint64_t)p[1] << 8) | ((uint64_t)p[2] << 16) | ((uint64_t)p[3] << 24)
               | ((uint64_t)p[4] << 32) | ((uint64_t)p[5] << 40) | ((uint64_t)p[6] << 48) | ((uint64_t)p[7] << 56);
    return (int64_t)u;
}

static inline int mulk_bson_put_cstr(uint8_t* b, size_t cap, size_t* pos, const char* s) {
    size_t len = strlen(s) + 1u;
    if (*pos + len > cap) return -1;
    memcpy(b + *pos, s, len);
    *pos += len;
    return 0;
}

static inline int mulk_bson_put_str(uint8_t* b, size_t cap, size_t* pos, const char* key, const char* val) {
    if (*pos + 1u > cap) return -1;
    b[(*pos)++] = 0x02u;
    if (mulk_bson_put_cstr(b, cap, pos, key) != 0) return -1;
    size_t vlen = strlen(val ? val : "") + 1u;
    if (*pos + 4u + vlen > cap) return -1;
    mulk_mongo_write_le32(b + *pos, (uint32_t)vlen);
    *pos += 4u;
    if (vlen > 1u) memcpy(b + *pos, val, vlen - 1u);
    b[*pos + vlen - 1u] = 0x00u;
    *pos += vlen;
    return 0;
}

static inline int mulk_bson_put_i32(uint8_t* b, size_t cap, size_t* pos, const char* key, int32_t val) {
    if (*pos + 1u > cap) return -1;
    b[(*pos)++] = 0x10u;
    if (mulk_bson_put_cstr(b, cap, pos, key) != 0) return -1;
    if (*pos + 4u > cap) return -1;
    mulk_mongo_write_le32(b + *pos, (uint32_t)val);
    *pos += 4u;
    return 0;
}

static inline int mulk_bson_put_i64(uint8_t* b, size_t cap, size_t* pos, const char* key, int64_t val) {
    if (*pos + 1u > cap) return -1;
    b[(*pos)++] = 0x12u;
    if (mulk_bson_put_cstr(b, cap, pos, key) != 0) return -1;
    if (*pos + 8u > cap) return -1;
    uint64_t u = (uint64_t)val;
    for (int i = 0; i < 8; ++i) b[*pos + (size_t)i] = (uint8_t)((u >> (i * 8)) & 0xFFu);
    *pos += 8u;
    return 0;
}

/* Parse top-level key/value pairs from JSON object into BSON elements */
static inline void mulk_bson_append_json_obj(uint8_t* b, size_t cap, size_t* pos, const char* json) {
    if (!json) return;
    const char* p = json;
    while (*p && *p != '{') p++;
    if (*p == '{') p++;
    while (*p) {
        while (*p == ' ' || *p == '\t' || *p == '\r' || *p == '\n' || *p == ',') p++;
        if (!*p || *p == '}') break;
        if (*p != '"') break;
        p++;
        char key[64];
        size_t kw = 0;
        while (*p && *p != '"') {
            if (*p == '\\' && p[1]) p++;
            if (kw + 1u < sizeof(key)) key[kw++] = *p;
            p++;
        }
        key[kw] = '\0';
        if (*p == '"') p++;
        while (*p == ' ' || *p == '\t' || *p == ':') p++;
        if (strcmp(key, "_id") == 0) {
            /* Caller writes _id explicitly or skip dup */
        }
        if (*p == '"') {
            p++;
            char val[512];
            size_t vw = 0;
            while (*p && *p != '"') {
                if (*p == '\\' && p[1]) p++;
                if (vw + 1u < sizeof(val)) val[vw++] = *p;
                p++;
            }
            val[vw] = '\0';
            if (*p == '"') p++;
            if (strcmp(key, "_id") != 0) (void)mulk_bson_put_str(b, cap, pos, key, val);
        } else if (strncmp(p, "true", 4) == 0 || strncmp(p, "false", 5) == 0) {
            int bv = (*p == 't') ? 1 : 0;
            p += bv ? 4 : 5;
            if (*pos + 1u + strlen(key) + 2u <= cap) {
                b[(*pos)++] = 0x08u;
                (void)mulk_bson_put_cstr(b, cap, pos, key);
                b[(*pos)++] = (uint8_t)bv;
            }
        } else if (*p == '-' || (*p >= '0' && *p <= '9')) {
            char* endp = NULL;
            long long nval = strtoll(p, &endp, 10);
            if (*endp == '.' || *endp == 'e' || *endp == 'E') {
                double dv = strtod(p, &endp);
                if (*pos + 1u + strlen(key) + 9u <= cap) {
                    b[(*pos)++] = 0x01u;
                    (void)mulk_bson_put_cstr(b, cap, pos, key);
                    uint64_t du = 0;
                    memcpy(&du, &dv, 8);
                    for (int k = 0; k < 8; ++k) b[*pos + (size_t)k] = (uint8_t)((du >> (k * 8)) & 0xFFu);
                    *pos += 8u;
                }
            } else {
                (void)mulk_bson_put_i64(b, cap, pos, key, (int64_t)nval);
            }
            if (endp && endp > p) p = endp; else break;
        } else {
            break;
        }
    }
}

static inline size_t mulk_bson_to_json(const uint8_t* doc, size_t doc_len, char* out, size_t cap) {
    if (!doc || doc_len < 5u || !out || cap < 4u) {
        if (out && cap > 0u) out[0] = '\0';
        return 0;
    }
    uint32_t dlen = mulk_mongo_read_le32(doc);
    if (dlen < 5u || (size_t)dlen > doc_len) dlen = (uint32_t)doc_len;
    size_t pos = 4u, w = 0u;
    out[w++] = '{';
    int first = 1;
    while (pos < (size_t)dlen - 1u && w + 8u < cap) {
        uint8_t tag = doc[pos++];
        if (tag == 0x00u) break;
        const char* name = (const char*)(doc + pos);
        size_t nlen = strnlen(name, (size_t)dlen - pos);
        if (pos + nlen >= (size_t)dlen) break;
        pos += nlen + 1u;

        if (!first && w + 2u < cap) out[w++] = ',';
        first = 0;
        int kn = snprintf(out + w, cap - w, "\"%s\":", name);
        if (kn > 0 && w + (size_t)kn < cap) w += (size_t)kn;

        if (tag == 0x02u && pos + 4u <= (size_t)dlen) {
            uint32_t sl = mulk_mongo_read_le32(doc + pos); pos += 4u;
            if (sl > 0u && pos + sl <= (size_t)dlen) {
                size_t text_len = sl - 1u;
                out[w++] = '"';
                for (size_t j = 0; j < text_len && w + 3u < cap; ++j) {
                    char ch = (char)doc[pos + j];
                    if (ch == '"' || ch == '\\') { out[w++] = '\\'; }
                    out[w++] = ch;
                }
                out[w++] = '"';
                pos += sl;
            } else break;
        } else if (tag == 0x10u && pos + 4u <= (size_t)dlen) {
            int32_t iv = (int32_t)mulk_mongo_read_le32(doc + pos); pos += 4u;
            int wn = snprintf(out + w, cap - w, "%d", iv);
            if (wn > 0 && w + (size_t)wn < cap) w += (size_t)wn;
        } else if (tag == 0x12u && pos + 8u <= (size_t)dlen) {
            int64_t lv = mulk_mongo_read_le64(doc + pos); pos += 8u;
            int wn = snprintf(out + w, cap - w, "%lld", (long long)lv);
            if (wn > 0 && w + (size_t)wn < cap) w += (size_t)wn;
        } else if (tag == 0x08u && pos + 1u <= (size_t)dlen) {
            int bv = doc[pos++];
            int wn = snprintf(out + w, cap - w, "%s", bv ? "true" : "false");
            if (wn > 0 && w + (size_t)wn < cap) w += (size_t)wn;
        } else if (tag == 0x01u && pos + 8u <= (size_t)dlen) {
            double dv = 0.0;
            memcpy(&dv, doc + pos, 8); pos += 8u;
            int wn = snprintf(out + w, cap - w, "%g", dv);
            if (wn > 0 && w + (size_t)wn < cap) w += (size_t)wn;
        } else if ((tag == 0x03u || tag == 0x04u) && pos + 4u <= (size_t)dlen) {
            uint32_t subl = mulk_mongo_read_le32(doc + pos);
            if (subl < 5u || pos + subl > (size_t)dlen) break;
            char sub_buf[1024];
            (void)mulk_bson_to_json(doc + pos, subl, sub_buf, sizeof(sub_buf));
            int wn = snprintf(out + w, cap - w, "%s", sub_buf);
            if (wn > 0 && w + (size_t)wn < cap) w += (size_t)wn;
            pos += subl;
        } else if (tag == 0x05u && pos + 5u <= (size_t)dlen) {
            uint32_t bl = mulk_mongo_read_le32(doc + pos); pos += 5u;
            if (pos + bl > (size_t)dlen) break;
            pos += bl;
            int wn = snprintf(out + w, cap - w, "\"<bin:%u>\"", bl);
            if (wn > 0 && w + (size_t)wn < cap) w += (size_t)wn;
        } else if (tag == 0x07u && pos + 12u <= (size_t)dlen) {
            pos += 12u;
            int wn = snprintf(out + w, cap - w, "\"<oid>\"");
            if (wn > 0 && w + (size_t)wn < cap) w += (size_t)wn;
        } else if ((tag == 0x09u || tag == 0x11u) && pos + 8u <= (size_t)dlen) {
            int64_t lv = mulk_mongo_read_le64(doc + pos); pos += 8u;
            int wn = snprintf(out + w, cap - w, "%lld", (long long)lv);
            if (wn > 0 && w + (size_t)wn < cap) w += (size_t)wn;
        } else if (tag == 0x0Au || tag == 0x06u || tag == 0x7Fu || tag == 0xFFu) {
            int wn = snprintf(out + w, cap - w, "null");
            if (wn > 0 && w + (size_t)wn < cap) w += (size_t)wn;
        } else if (tag == 0x13u && pos + 16u <= (size_t)dlen) {
            pos += 16u;
            int wn = snprintf(out + w, cap - w, "0");
            if (wn > 0 && w + (size_t)wn < cap) w += (size_t)wn;
        } else {
            break;
        }
    }
    if (w + 2u <= cap) {
        out[w++] = '}';
        out[w] = '\0';
    }
    return w;
}

static inline size_t mulk_bson_elem_payload_size(uint8_t tag, const uint8_t* p, size_t rem) {
    if (tag == 0x01u || tag == 0x09u || tag == 0x11u || tag == 0x12u) return rem >= 8u ? 8u : rem + 1u;
    if (tag == 0x02u || tag == 0x0Du || tag == 0x0Eu) {
        if (rem < 4u) return rem + 1u;
        uint32_t sl = mulk_mongo_read_le32(p);
        return (4u + (size_t)sl <= rem) ? (4u + (size_t)sl) : rem + 1u;
    }
    if (tag == 0x03u || tag == 0x04u) {
        if (rem < 4u) return rem + 1u;
        uint32_t subl = mulk_mongo_read_le32(p);
        return (subl >= 5u && (size_t)subl <= rem) ? (size_t)subl : rem + 1u;
    }
    if (tag == 0x05u) {
        if (rem < 5u) return rem + 1u;
        uint32_t bl = mulk_mongo_read_le32(p);
        return (5u + (size_t)bl <= rem) ? (5u + (size_t)bl) : rem + 1u;
    }
    if (tag == 0x06u || tag == 0x0Au || tag == 0x7Fu || tag == 0xFFu) return 0u;
    if (tag == 0x07u) return rem >= 12u ? 12u : rem + 1u;
    if (tag == 0x08u) return rem >= 1u ? 1u : rem + 1u;
    if (tag == 0x10u) return rem >= 4u ? 4u : rem + 1u;
    if (tag == 0x13u) return rem >= 16u ? 16u : rem + 1u;
    return rem + 1u;
}

static inline int mulk_bson_find_num_field_depth(
    const uint8_t* doc, size_t doc_len, const char* target, int64_t* out_val, int depth
) {
    if (!doc || doc_len < 5u || !target || depth > 4) return 0;
    size_t pos = 4u;
    /* Pass 1: top-level keys first; Pass 2 (when depth == 0..3): recurse into 0x03/0x04 */
    while (pos + 1u < doc_len) {
        uint8_t tag = doc[pos++];
        if (tag == 0x00u) break;
        const char* name = (const char*)(doc + pos);
        size_t nlen = strnlen(name, doc_len - pos);
        if (pos + nlen >= doc_len) break;
        pos += nlen + 1u;
        int match = (strcmp(name, target) == 0);
        size_t rem = doc_len - pos;
        size_t step = mulk_bson_elem_payload_size(tag, doc + pos, rem);
        if (step > rem) break;
        if (match) {
            if (tag == 0x10u) { *out_val = (int64_t)(int32_t)mulk_mongo_read_le32(doc + pos); return 1; }
            if (tag == 0x12u) { *out_val = mulk_mongo_read_le64(doc + pos); return 1; }
            if (tag == 0x01u) { double dv = 0.0; memcpy(&dv, doc + pos, 8); *out_val = (int64_t)dv; return 1; }
        }
        pos += step;
    }
    if (depth < 4) {
        pos = 4u;
        while (pos + 1u < doc_len) {
            uint8_t tag = doc[pos++];
            if (tag == 0x00u) break;
            const char* name = (const char*)(doc + pos);
            size_t nlen = strnlen(name, doc_len - pos);
            if (pos + nlen >= doc_len) break;
            pos += nlen + 1u;
            size_t rem = doc_len - pos;
            size_t step = mulk_bson_elem_payload_size(tag, doc + pos, rem);
            if (step > rem) break;
            if ((tag == 0x03u || tag == 0x04u) &&
                mulk_bson_find_num_field_depth(doc + pos, step, target, out_val, depth + 1)) {
                return 1;
            }
            pos += step;
        }
    }
    return 0;
}

static inline int mulk_bson_find_num_field(const uint8_t* doc, size_t doc_len, const char* target, int64_t* out_val) {
    return mulk_bson_find_num_field_depth(doc, doc_len, target, out_val, 0);
}

static inline bool mulk_mongo_io_send(MulkMongoConn* c, const uint8_t* buf, size_t len) {
    if (!c || c->sock_fd < 0) return false;
    if (c->tls_conn) return mulk_tls_write_all_conn(c->tls_conn, buf, len) == (ssize_t)len;
    size_t sent = 0;
    while (sent < len) {
        ssize_t n = mulk_compat_sock_send(c->sock_fd, buf + sent, len - sent, 0);
        if (n <= 0) return false;
        sent += (size_t)n;
    }
    return true;
}

static inline bool mulk_mongo_io_recv_exact(MulkMongoConn* c, uint8_t* buf, size_t need) {
    if (!c || c->sock_fd < 0) return false;
    size_t got = 0;
    while (got < need) {
        ssize_t n = c->tls_conn ? mulk_tls_read_conn(c->tls_conn, buf + got, need - got)
                                : mulk_compat_sock_recv(c->sock_fd, buf + got, need - got, 0);
        if (n <= 0) return false;
        got += (size_t)n;
    }
    return true;
}

/* Dispatch live OP_MSG (opcode 2013) section-0 BSON command and receive section-0 reply BSON */
static inline int mulk_mongo_wire_rpc(
    MulkMongoConn* c, const uint8_t* cmd_bson, size_t cmd_len,
    uint8_t* resp_bson, size_t resp_cap, size_t* out_resp_len
) {
    if (!c || !c->tcp_live || !cmd_bson || cmd_len < 5u) return -1;
    uint8_t wire[2048];
    if (21u + cmd_len > sizeof(wire)) return -1;
    uint32_t req_id = (uint32_t)c->next_req_id++;
    uint32_t total = (uint32_t)(21u + cmd_len);
    mulk_mongo_write_le32(wire + 0, total);
    mulk_mongo_write_le32(wire + 4, req_id);
    mulk_mongo_write_le32(wire + 8, 0u);
    mulk_mongo_write_le32(wire + 12, 2013u);
    mulk_mongo_write_le32(wire + 16, 0u);
    wire[20] = 0u;
    memcpy(wire + 21, cmd_bson, cmd_len);

    if (!mulk_mongo_io_send(c, wire, total)) return -1;
    uint8_t hdr[21];
    if (!mulk_mongo_io_recv_exact(c, hdr, 21u)) return -1;
    uint32_t rtotal = mulk_mongo_read_le32(hdr + 0);
    uint32_t rop = mulk_mongo_read_le32(hdr + 12);
    if (rtotal < 26u || rop != 2013u || hdr[20] != 0u) return -1;
    size_t body_len = (size_t)(rtotal - 21u);
    if (body_len > resp_cap) return -1;
    if (!mulk_mongo_io_recv_exact(c, resp_bson, body_len)) return -1;
    if (out_resp_len) *out_resp_len = body_len;
    return 0;
}

/* Build genuine MongoDB OP_MSG (opCode=2013, section kind=0, BSON document {cmd: col, $db: db}) */
MULK_NOSQL_UNUSED static inline const char* mulk_mongo_encode_opmsg_hex(
    const char* command_name, const char* collection, const char* db_name, int64_t req_id
) {
    char* out = mulk_nosql_next_slot();
    const char* cmd = (command_name && command_name[0]) ? command_name : "find";
    const char* col = (collection && collection[0]) ? collection : "items";
    const char* dbn = (db_name && db_name[0]) ? db_name : "mulk";

    uint8_t bson[512];
    size_t bpos = 4u;
    /* Element 1: string cmd = col */
    bson[bpos++] = 0x02u;
    size_t clen = strlen(cmd);
    if (clen > 48u) clen = 48u;
    memcpy(bson + bpos, cmd, clen); bpos += clen; bson[bpos++] = 0x00u;
    size_t vlen = strlen(col) + 1u;
    if (vlen > 128u) vlen = 128u;
    bpos += (size_t)mulk_mongo_write_le32(bson + bpos, (uint32_t)vlen);
    memcpy(bson + bpos, col, vlen - 1u); bpos += vlen - 1u; bson[bpos++] = 0x00u;

    /* Element 2: string $db = dbn */
    bson[bpos++] = 0x02u;
    memcpy(bson + bpos, "$db", 4u); bpos += 4u;
    size_t dlen = strlen(dbn) + 1u;
    if (dlen > 64u) dlen = 64u;
    bpos += (size_t)mulk_mongo_write_le32(bson + bpos, (uint32_t)dlen);
    memcpy(bson + bpos, dbn, dlen - 1u); bpos += dlen - 1u; bson[bpos++] = 0x00u;
    bson[bpos++] = 0x00u; /* BSON EOO */
    mulk_mongo_write_le32(bson, (uint32_t)bpos);

    /* MsgHeader (16 bytes) + flagBits (4) + sectionKind (1) + bson */
    uint8_t wire[600];
    uint32_t total_len = (uint32_t)(16u + 4u + 1u + bpos);
    mulk_mongo_write_le32(wire + 0, total_len);
    mulk_mongo_write_le32(wire + 4, (uint32_t)(req_id > 0 ? req_id : 1));
    mulk_mongo_write_le32(wire + 8, 0u);
    mulk_mongo_write_le32(wire + 12, 2013u); /* OP_MSG */
    mulk_mongo_write_le32(wire + 16, 0u);    /* flagBits */
    wire[20] = 0u;                           /* Section kind 0: body */
    memcpy(wire + 21, bson, bpos);

    static const char HEX[] = "0123456789abcdef";
    size_t hpos = 0;
    for (uint32_t i = 0; i < total_len && hpos + 2u < 2048u; ++i) {
        out[hpos++] = HEX[(wire[i] >> 4) & 0x0Fu];
        out[hpos++] = HEX[wire[i] & 0x0Fu];
    }
    out[hpos] = '\0';
    return out;
}

MULK_NOSQL_UNUSED static inline int64_t mulk_mongo_verify_opmsg_hex(const char* hex) {
    if (!hex) return 0;
    size_t hlen = strlen(hex);
    if (hlen < 52u || (hlen % 2u) != 0u || hlen > 1900u) return 0;
    uint8_t wire[1000];
    size_t wlen = hlen / 2u;
    for (size_t i = 0; i < wlen; ++i) {
        int hi = mulk_nosql_hex_nibble(hex[i * 2u]);
        int lo = mulk_nosql_hex_nibble(hex[i * 2u + 1u]);
        if (hi < 0 || lo < 0) return 0;
        wire[i] = (uint8_t)((hi << 4) | lo);
    }
    uint32_t msg_len = (uint32_t)wire[0] | ((uint32_t)wire[1] << 8) | ((uint32_t)wire[2] << 16) | ((uint32_t)wire[3] << 24);
    uint32_t opcode = (uint32_t)wire[12] | ((uint32_t)wire[13] << 8) | ((uint32_t)wire[14] << 16) | ((uint32_t)wire[15] << 24);
    uint32_t bson_len = (uint32_t)wire[21] | ((uint32_t)wire[22] << 8) | ((uint32_t)wire[23] << 16) | ((uint32_t)wire[24] << 24);
    if ((size_t)msg_len != wlen || opcode != 2013u || wire[20] != 0u) return 0;
    if ((size_t)(21u + bson_len) != wlen || wire[wlen - 1u] != 0x00u) return 0;
    return 1;
}

static inline int mulk_mongo_connect_tcp_tls(
    const char* uri, int* out_fd, MulkTlsCtx** out_ctx, MulkTlsConn** out_conn
) {
    *out_fd = -1;
    *out_ctx = NULL;
    *out_conn = NULL;
    if (!uri || strncmp(uri, "memory://", 9) == 0) return 0;
    const char* rest = strstr(uri, "://");
    if (!rest) return 0;
    int use_tls = (strncmp(uri, "mongodb+srv://", 14) == 0) ? 1 : 0;
    char opt[32], ca_file[256];
    if (mulk_tls_url_param(uri, "tls", opt, sizeof(opt)) && strcmp(opt, "true") == 0) use_tls = 1;
    if (mulk_tls_url_param(uri, "ssl", opt, sizeof(opt)) && strcmp(opt, "true") == 0) use_tls = 1;
    int verify_peer = 0;
    if (mulk_tls_url_param(uri, "verify", opt, sizeof(opt)) && strcmp(opt, "full") == 0) verify_peer = 1;
    if (mulk_tls_url_param(uri, "tlsAllowInvalidCertificates", opt, sizeof(opt)) && strcmp(opt, "true") == 0) verify_peer = 0;
    ca_file[0] = '\0';
    (void)mulk_tls_url_param(uri, "tlsCAFile", ca_file, sizeof(ca_file));
    if (use_tls && !mulk_tls_available()) return 0;

    rest += 3;
    const char* at = strchr(rest, '@');
    if (at) rest = at + 1;
    const char* slash = strchr(rest, '/');
    const char* q = strchr(rest, '?');
    const char* end = rest + strlen(rest);
    if (slash && slash < end) end = slash;
    if (q && q < end) end = q;
    const char* comma = (const char*)memchr(rest, ',', (size_t)(end - rest));
    if (comma) end = comma;
    size_t span = (size_t)(end - rest);
    if (span == 0 || span >= 128u) return 0;

    char host[128] = {0};
    int port = 27017;
    const char* colon = (const char*)memchr(rest, ':', span);
    if (colon) {
        size_t hl = (size_t)(colon - rest);
        if (hl == 0 || hl >= sizeof(host)) return 0;
        memcpy(host, rest, hl);
        int p = atoi(colon + 1);
        if (p > 0 && p <= 65535) port = p;
    } else {
        memcpy(host, rest, span);
    }

    int fd = mulk_http_tcp_connect(host, port, 250);
    if (fd < 0) return 0;

    if (use_tls) {
        MulkTlsCtx* ctx = mulk_tls_client_ctx_new(verify_peer, ca_file[0] ? ca_file : NULL, NULL, 0);
        MulkTlsConn* conn = ctx ? mulk_tls_connect_fd(ctx, fd, host) : NULL;
        if (!conn) {
            if (ctx) mulk_tls_ctx_free(ctx);
            mulk_compat_sock_close(fd);
            return -1;
        }
        *out_fd = fd;
        *out_ctx = ctx;
        *out_conn = conn;
        return 2;
    }
    *out_fd = fd;
    return 1;
}

MULK_NOSQL_UNUSED static inline int64_t mulk_mongo_connect(const char* uri) {
    for (int i = 0; i < MULK_MONGO_MAX_CONNS; ++i) {
        if (!mulk_mongo_conns[i].open) {
            memset(&mulk_mongo_conns[i], 0, sizeof(MulkMongoConn));
            mulk_mongo_conns[i].open = 1;
            mulk_mongo_conns[i].sock_fd = -1;
            mulk_mongo_conns[i].next_req_id = 1;
            snprintf(mulk_mongo_conns[i].db_name, 64, "mulk");
            if (uri && uri[0]) {
                const char* scheme = strstr(uri, "://");
                const char* slash = strrchr(uri, '/');
                if (scheme && slash && slash[1] && slash > scheme + 2) {
                    snprintf(mulk_mongo_conns[i].db_name, 64, "%s", slash + 1);
                    char* qm = strchr(mulk_mongo_conns[i].db_name, '?');
                    if (qm) *qm = '\0';
                }
                int live = mulk_mongo_connect_tcp_tls(
                    uri, &mulk_mongo_conns[i].sock_fd, &mulk_mongo_conns[i].tls_ctx, &mulk_mongo_conns[i].tls_conn
                );
                if (live < 0) {
                    mulk_mongo_conns[i].open = 0;
                    return -1;
                }
                if (live >= 1) mulk_mongo_conns[i].tcp_live = 1;
                if (live == 2) mulk_mongo_conns[i].tls_live = 1;
            }
            return (int64_t)i;
        }
    }
    return -1;
}

MULK_NOSQL_UNUSED static inline int64_t mulk_mongo_insert_one(
    int64_t conn, const char* collection, const char* id, const char* doc_json
) {
    if (conn < 0 || conn >= MULK_MONGO_MAX_CONNS || !mulk_mongo_conns[conn].open) return -1;
    if (!collection || !id || !id[0] || !doc_json) return -1;
    MulkMongoConn* c = &mulk_mongo_conns[conn];
    if (c->tcp_live) {
        uint8_t cmd[1536];
        size_t pos = 4u;
        (void)mulk_bson_put_str(cmd, sizeof(cmd), &pos, "insert", collection);
        /* Build BSON array "documents": [ { "_id": id, ...fields } ] */
        cmd[pos++] = 0x04u;
        (void)mulk_bson_put_cstr(cmd, sizeof(cmd), &pos, "documents");
        size_t arr_start = pos; pos += 4u;
        cmd[pos++] = 0x03u;
        (void)mulk_bson_put_cstr(cmd, sizeof(cmd), &pos, "0");
        size_t doc_start = pos; pos += 4u;
        (void)mulk_bson_put_str(cmd, sizeof(cmd), &pos, "_id", id);
        (void)mulk_bson_put_i64(cmd, sizeof(cmd), &pos, "_v", 1);
        mulk_bson_append_json_obj(cmd, sizeof(cmd), &pos, doc_json);
        cmd[pos++] = 0x00u;
        mulk_mongo_write_le32(cmd + doc_start, (uint32_t)(pos - doc_start));
        cmd[pos++] = 0x00u;
        mulk_mongo_write_le32(cmd + arr_start, (uint32_t)(pos - arr_start));
        (void)mulk_bson_put_str(cmd, sizeof(cmd), &pos, "$db", c->db_name);
        cmd[pos++] = 0x00u;
        mulk_mongo_write_le32(cmd, (uint32_t)pos);

        uint8_t resp[2048];
        size_t rlen = 0;
        if (mulk_mongo_wire_rpc(c, cmd, pos, resp, sizeof(resp), &rlen) != 0) return -1;
        int64_t code = 0, ok = 0, n = 0;
        if (mulk_bson_find_num_field(resp, rlen, "code", &code) && code == 11000) return -2;
        if (mulk_bson_find_num_field(resp, rlen, "ok", &ok) && ok == 0) return -1;
        return mulk_bson_find_num_field(resp, rlen, "n", &n) ? n : 1;
    }
    for (int i = 0; i < MULK_MONGO_MAX_DOCS; ++i) {
        if (c->docs[i].in_use && strcmp(c->docs[i].collection, collection) == 0 && strcmp(c->docs[i].id, id) == 0) {
            return -2; /* Duplicate _id E11000 */
        }
    }
    for (int i = 0; i < MULK_MONGO_MAX_DOCS; ++i) {
        if (!c->docs[i].in_use) {
            c->docs[i].in_use = 1;
            snprintf(c->docs[i].collection, 64, "%s", collection);
            snprintf(c->docs[i].id, 128, "%s", id);
            c->docs[i].version = 1;
            snprintf(c->docs[i].doc_json, 768, "%s", doc_json);
            return 1;
        }
    }
    return -1;
}

MULK_NOSQL_UNUSED static inline const char* mulk_mongo_find_one(
    int64_t conn, const char* collection, const char* filter_key, const char* filter_val
) {
    char* out = mulk_nosql_next_slot();
    if (conn < 0 || conn >= MULK_MONGO_MAX_CONNS || !mulk_mongo_conns[conn].open) return out;
    if (!collection) return out;
    MulkMongoConn* c = &mulk_mongo_conns[conn];
    if (c->tcp_live) {
        uint8_t cmd[1024];
        size_t pos = 4u;
        (void)mulk_bson_put_str(cmd, sizeof(cmd), &pos, "find", collection);
        cmd[pos++] = 0x03u;
        (void)mulk_bson_put_cstr(cmd, sizeof(cmd), &pos, "filter");
        size_t fstart = pos; pos += 4u;
        if (filter_key && filter_key[0] && filter_val) {
            (void)mulk_bson_put_str(cmd, sizeof(cmd), &pos, filter_key, filter_val);
        }
        cmd[pos++] = 0x00u;
        mulk_mongo_write_le32(cmd + fstart, (uint32_t)(pos - fstart));
        (void)mulk_bson_put_i32(cmd, sizeof(cmd), &pos, "limit", 1);
        (void)mulk_bson_put_str(cmd, sizeof(cmd), &pos, "$db", c->db_name);
        cmd[pos++] = 0x00u;
        mulk_mongo_write_le32(cmd, (uint32_t)pos);

        uint8_t resp[2048];
        size_t rlen = 0;
        if (mulk_mongo_wire_rpc(c, cmd, pos, resp, sizeof(resp), &rlen) == 0) {
            char full_json[2048];
            (void)mulk_bson_to_json(resp, rlen, full_json, sizeof(full_json));
            const char* fb = strstr(full_json, "\"firstBatch\"");
            const char* docp = fb ? strstr(fb, "\"0\":{") : NULL;
            if (!docp && fb) docp = strchr(fb, '{');
            if (docp) {
                const char* obj = (docp[0] == '"') ? (docp + 4) : docp;
                snprintf(out, 2048u, "%s", obj);
            } else {
                snprintf(out, 2048u, "%s", full_json);
            }
        }
        return out;
    }
    for (int i = 0; i < MULK_MONGO_MAX_DOCS; ++i) {
        if (!c->docs[i].in_use || strcmp(c->docs[i].collection, collection) != 0) continue;
        if (!filter_key || !filter_key[0]) {
            snprintf(out, 2048u, "%s", c->docs[i].doc_json);
            return out;
        }
        if (strcmp(filter_key, "_id") == 0) {
            if (filter_val && strcmp(c->docs[i].id, filter_val) == 0) {
                snprintf(out, 2048u, "%s", c->docs[i].doc_json);
                return out;
            }
            continue;
        }
        char val_buf[256];
        if (mulk_nosql_json_get(c->docs[i].doc_json, filter_key, val_buf, sizeof(val_buf)) &&
            filter_val && strcmp(val_buf, filter_val) == 0) {
            snprintf(out, 2048u, "%s", c->docs[i].doc_json);
            return out;
        }
    }
    return out;
}

MULK_NOSQL_UNUSED static inline int64_t mulk_mongo_update_one(
    int64_t conn, const char* collection, const char* id, const char* new_doc_json
) {
    if (conn < 0 || conn >= MULK_MONGO_MAX_CONNS || !mulk_mongo_conns[conn].open) return -1;
    if (!collection || !id || !new_doc_json) return -1;
    MulkMongoConn* c = &mulk_mongo_conns[conn];
    if (c->tcp_live) {
        uint8_t cmd[1536];
        size_t pos = 4u;
        (void)mulk_bson_put_str(cmd, sizeof(cmd), &pos, "update", collection);
        cmd[pos++] = 0x04u;
        (void)mulk_bson_put_cstr(cmd, sizeof(cmd), &pos, "updates");
        size_t arr_s = pos; pos += 4u;
        cmd[pos++] = 0x03u;
        (void)mulk_bson_put_cstr(cmd, sizeof(cmd), &pos, "0");
        size_t u0_s = pos; pos += 4u;
        cmd[pos++] = 0x03u; (void)mulk_bson_put_cstr(cmd, sizeof(cmd), &pos, "q");
        size_t qs = pos; pos += 4u;
        (void)mulk_bson_put_str(cmd, sizeof(cmd), &pos, "_id", id);
        cmd[pos++] = 0x00u; mulk_mongo_write_le32(cmd + qs, (uint32_t)(pos - qs));
        cmd[pos++] = 0x03u; (void)mulk_bson_put_cstr(cmd, sizeof(cmd), &pos, "u");
        size_t us = pos; pos += 4u;
        cmd[pos++] = 0x03u; (void)mulk_bson_put_cstr(cmd, sizeof(cmd), &pos, "$set");
        size_t ss = pos; pos += 4u;
        mulk_bson_append_json_obj(cmd, sizeof(cmd), &pos, new_doc_json);
        cmd[pos++] = 0x00u; mulk_mongo_write_le32(cmd + ss, (uint32_t)(pos - ss));
        cmd[pos++] = 0x00u; mulk_mongo_write_le32(cmd + us, (uint32_t)(pos - us));
        cmd[pos++] = 0x00u; mulk_mongo_write_le32(cmd + u0_s, (uint32_t)(pos - u0_s));
        cmd[pos++] = 0x00u; mulk_mongo_write_le32(cmd + arr_s, (uint32_t)(pos - arr_s));
        (void)mulk_bson_put_str(cmd, sizeof(cmd), &pos, "$db", c->db_name);
        cmd[pos++] = 0x00u; mulk_mongo_write_le32(cmd, (uint32_t)pos);

        uint8_t resp[1024]; size_t rlen = 0;
        if (mulk_mongo_wire_rpc(c, cmd, pos, resp, sizeof(resp), &rlen) != 0) return -1;
        int64_t nmod = 0, n = 0;
        if (mulk_bson_find_num_field(resp, rlen, "nModified", &nmod)) return nmod;
        return mulk_bson_find_num_field(resp, rlen, "n", &n) ? n : 1;
    }
    for (int i = 0; i < MULK_MONGO_MAX_DOCS; ++i) {
        if (c->docs[i].in_use && strcmp(c->docs[i].collection, collection) == 0 && strcmp(c->docs[i].id, id) == 0) {
            c->docs[i].version++;
            snprintf(c->docs[i].doc_json, 768, "%s", new_doc_json);
            return c->docs[i].version;
        }
    }
    return 0;
}

MULK_NOSQL_UNUSED static inline int64_t mulk_mongo_delete_one(
    int64_t conn, const char* collection, const char* id
) {
    if (conn < 0 || conn >= MULK_MONGO_MAX_CONNS || !mulk_mongo_conns[conn].open) return -1;
    MulkMongoConn* c = &mulk_mongo_conns[conn];
    if (c->tcp_live && id) {
        uint8_t cmd[768];
        size_t pos = 4u;
        (void)mulk_bson_put_str(cmd, sizeof(cmd), &pos, "delete", collection);
        cmd[pos++] = 0x04u; (void)mulk_bson_put_cstr(cmd, sizeof(cmd), &pos, "deletes");
        size_t as = pos; pos += 4u;
        cmd[pos++] = 0x03u; (void)mulk_bson_put_cstr(cmd, sizeof(cmd), &pos, "0");
        size_t ds = pos; pos += 4u;
        cmd[pos++] = 0x03u; (void)mulk_bson_put_cstr(cmd, sizeof(cmd), &pos, "q");
        size_t qs = pos; pos += 4u;
        (void)mulk_bson_put_str(cmd, sizeof(cmd), &pos, "_id", id);
        cmd[pos++] = 0x00u; mulk_mongo_write_le32(cmd + qs, (uint32_t)(pos - qs));
        (void)mulk_bson_put_i32(cmd, sizeof(cmd), &pos, "limit", 1);
        cmd[pos++] = 0x00u; mulk_mongo_write_le32(cmd + ds, (uint32_t)(pos - ds));
        cmd[pos++] = 0x00u; mulk_mongo_write_le32(cmd + as, (uint32_t)(pos - as));
        (void)mulk_bson_put_str(cmd, sizeof(cmd), &pos, "$db", c->db_name);
        cmd[pos++] = 0x00u; mulk_mongo_write_le32(cmd, (uint32_t)pos);

        uint8_t resp[512]; size_t rlen = 0;
        if (mulk_mongo_wire_rpc(c, cmd, pos, resp, sizeof(resp), &rlen) != 0) return -1;
        int64_t n = 0;
        return mulk_bson_find_num_field(resp, rlen, "n", &n) ? n : 1;
    }
    for (int i = 0; i < MULK_MONGO_MAX_DOCS; ++i) {
        if (c->docs[i].in_use && strcmp(c->docs[i].collection, collection) == 0 && strcmp(c->docs[i].id, id) == 0) {
            c->docs[i].in_use = 0;
            return 1;
        }
    }
    return 0;
}

MULK_NOSQL_UNUSED static inline int64_t mulk_mongo_count(int64_t conn, const char* collection) {
    if (conn < 0 || conn >= MULK_MONGO_MAX_CONNS || !mulk_mongo_conns[conn].open || !collection) return -1;
    MulkMongoConn* c = &mulk_mongo_conns[conn];
    if (c->tcp_live) {
        uint8_t cmd[512];
        size_t pos = 4u;
        (void)mulk_bson_put_str(cmd, sizeof(cmd), &pos, "count", collection);
        (void)mulk_bson_put_str(cmd, sizeof(cmd), &pos, "$db", c->db_name);
        cmd[pos++] = 0x00u; mulk_mongo_write_le32(cmd, (uint32_t)pos);
        uint8_t resp[512]; size_t rlen = 0;
        if (mulk_mongo_wire_rpc(c, cmd, pos, resp, sizeof(resp), &rlen) != 0) return -1;
        int64_t n = 0;
        return mulk_bson_find_num_field(resp, rlen, "n", &n) ? n : 0;
    }
    int64_t cnt = 0;
    for (int i = 0; i < MULK_MONGO_MAX_DOCS; ++i) {
        if (c->docs[i].in_use && strcmp(c->docs[i].collection, collection) == 0) cnt++;
    }
    return cnt;
}

MULK_NOSQL_UNUSED static inline int64_t mulk_mongo_create_index(
    int64_t conn, const char* collection, const char* field
) {
    if (conn < 0 || conn >= MULK_MONGO_MAX_CONNS || !mulk_mongo_conns[conn].open) return -1;
    MulkMongoConn* c = &mulk_mongo_conns[conn];
    if (c->index_count >= 8u || !collection || !field) return -1;
    snprintf(c->index_cols[c->index_count++], 64, "%s.%s", collection, field);
    return (int64_t)c->index_count;
}

MULK_NOSQL_UNUSED static inline int64_t mulk_mongo_close(int64_t conn) {
    if (conn < 0 || conn >= MULK_MONGO_MAX_CONNS || !mulk_mongo_conns[conn].open) return -1;
    if (mulk_mongo_conns[conn].tls_conn) {
        mulk_tls_close_conn(mulk_mongo_conns[conn].tls_conn);
        mulk_mongo_conns[conn].tls_conn = NULL;
    }
    if (mulk_mongo_conns[conn].tls_ctx) {
        mulk_tls_ctx_free(mulk_mongo_conns[conn].tls_ctx);
        mulk_mongo_conns[conn].tls_ctx = NULL;
    }
    if (mulk_mongo_conns[conn].sock_fd >= 0) mulk_compat_sock_close(mulk_mongo_conns[conn].sock_fd);
    mulk_mongo_conns[conn].open = 0;
    return 0;
}

/* ============================================================================
 * 2. Amazon DynamoDB PK+SK Engine + Conditional Put + Change Streams + AWS SigV4
 * ============================================================================ */

enum { MULK_DYNO_MAX_TABLES = 8, MULK_DYNO_MAX_ITEMS = 128, MULK_DYNO_STREAM_CAP = 32 };

typedef struct {
    int in_use;
    char pk[128];
    char sk[128];
    int64_t rev;
    char attrs_json[512];
} MulkDynoItem;

typedef struct {
    int open;
    char table_name[64];
    char endpoint[128];
    MulkDynoItem items[MULK_DYNO_MAX_ITEMS];
    char stream[MULK_DYNO_STREAM_CAP][256];
    int64_t stream_seq;
} MulkDynoTable;

MULK_NOSQL_UNUSED static MulkDynoTable mulk_dyno_tables[MULK_DYNO_MAX_TABLES];

/* Real AWS Signature Version 4 HMAC-SHA256 Canonical Request Key Derivation */
MULK_NOSQL_UNUSED static inline const char* mulk_dynamo_sign_sigv4(
    const char* secret_key, const char* date_yyyymmdd, const char* region,
    const char* target_op, const char* payload_json
) {
    char* out = mulk_nosql_next_slot();
    if (!secret_key || !date_yyyymmdd || !region || !target_op) return out;

    const char* p = payload_json ? payload_json : "{}";
    const char* phex = mulk_sha256_hex(p);
    char canonical[1024];
    snprintf(
        canonical, sizeof(canonical),
        "POST\n/\n\nhost:dynamodb.%s.amazonaws.com\nx-amz-target:%s\n\nhost;x-amz-target\n%s",
        region, target_op, phex
    );
    const char* chash = mulk_sha256_hex(canonical);
    char str_to_sign[1024];
    snprintf(
        str_to_sign, sizeof(str_to_sign),
        "AWS4-HMAC-SHA256\n%sT000000Z\n%s/%s/dynamodb/aws4_request\n%s",
        date_yyyymmdd, date_yyyymmdd, region, chash
    );

    char kinit[256];
    snprintf(kinit, sizeof(kinit), "AWS4%s", secret_key);
    uint8_t kdate[32], kreg[32], ksvc[32], ksign[32], sig[32];
    mulk_hmac_sha256((const uint8_t*)kinit, strlen(kinit), (const uint8_t*)date_yyyymmdd, strlen(date_yyyymmdd), kdate);
    mulk_hmac_sha256(kdate, 32u, (const uint8_t*)region, strlen(region), kreg);
    mulk_hmac_sha256(kreg, 32u, (const uint8_t*)"dynamodb", 8u, ksvc);
    mulk_hmac_sha256(ksvc, 32u, (const uint8_t*)"aws4_request", 12u, ksign);
    mulk_hmac_sha256(ksign, 32u, (const uint8_t*)str_to_sign, strlen(str_to_sign), sig);
    static const char HEX[] = "0123456789abcdef";
    for (size_t i = 0; i < 32u; ++i) {
        out[i * 2u] = HEX[(sig[i] >> 4) & 0x0Fu];
        out[i * 2u + 1u] = HEX[sig[i] & 0x0Fu];
    }
    out[64] = '\0';
    return out;
}

static inline void mulk_dyno_push_stream(MulkDynoTable* t, const char* kind, const char* pk, const char* sk) {
    int64_t seq = ++t->stream_seq;
    size_t idx = (size_t)((seq - 1) % MULK_DYNO_STREAM_CAP);
    snprintf(t->stream[idx], 256, "%lld|%s|%s|%s", (long long)seq, kind, pk, sk);
}

MULK_NOSQL_UNUSED static inline int64_t mulk_dynamo_open(const char* table_name, const char* endpoint) {
    if (!table_name || !table_name[0]) return -1;
    for (int i = 0; i < MULK_DYNO_MAX_TABLES; ++i) {
        if (!mulk_dyno_tables[i].open) {
            memset(&mulk_dyno_tables[i], 0, sizeof(MulkDynoTable));
            mulk_dyno_tables[i].open = 1;
            snprintf(mulk_dyno_tables[i].table_name, 64, "%s", table_name);
            snprintf(mulk_dyno_tables[i].endpoint, 128, "%s", endpoint ? endpoint : "local://dynamodb");
            return (int64_t)i;
        }
    }
    return -1;
}

MULK_NOSQL_UNUSED static inline int64_t mulk_dynamo_put_item(
    int64_t td, const char* pk, const char* sk, const char* attrs_json, int64_t if_absent
) {
    if (td < 0 || td >= MULK_DYNO_MAX_TABLES || !mulk_dyno_tables[td].open) return -1;
    if (!pk || !pk[0] || !sk || !attrs_json) return -1;
    MulkDynoTable* t = &mulk_dyno_tables[td];
    for (int i = 0; i < MULK_DYNO_MAX_ITEMS; ++i) {
        if (t->items[i].in_use && strcmp(t->items[i].pk, pk) == 0 && strcmp(t->items[i].sk, sk) == 0) {
            if (if_absent != 0) return -2; /* ConditionalCheckFailedException */
            t->items[i].rev++;
            snprintf(t->items[i].attrs_json, 512, "%s", attrs_json);
            mulk_dyno_push_stream(t, "MODIFY", pk, sk);
            return t->items[i].rev;
        }
    }
    for (int i = 0; i < MULK_DYNO_MAX_ITEMS; ++i) {
        if (!t->items[i].in_use) {
            t->items[i].in_use = 1;
            snprintf(t->items[i].pk, 128, "%s", pk);
            snprintf(t->items[i].sk, 128, "%s", sk);
            t->items[i].rev = 1;
            snprintf(t->items[i].attrs_json, 512, "%s", attrs_json);
            mulk_dyno_push_stream(t, "INSERT", pk, sk);
            return 1;
        }
    }
    return -1;
}

MULK_NOSQL_UNUSED static inline int64_t mulk_dynamo_update_conditional(
    int64_t td, const char* pk, const char* sk, int64_t expected_rev, const char* attrs_json
) {
    if (td < 0 || td >= MULK_DYNO_MAX_TABLES || !mulk_dyno_tables[td].open) return -1;
    if (!pk || !sk || !attrs_json) return -1;
    MulkDynoTable* t = &mulk_dyno_tables[td];
    for (int i = 0; i < MULK_DYNO_MAX_ITEMS; ++i) {
        if (t->items[i].in_use && strcmp(t->items[i].pk, pk) == 0 && strcmp(t->items[i].sk, sk) == 0) {
            if (t->items[i].rev != expected_rev) return -2;
            t->items[i].rev++;
            snprintf(t->items[i].attrs_json, 512, "%s", attrs_json);
            mulk_dyno_push_stream(t, "MODIFY", pk, sk);
            return t->items[i].rev;
        }
    }
    return -1;
}

MULK_NOSQL_UNUSED static inline const char* mulk_dynamo_get_item(
    int64_t td, const char* pk, const char* sk
) {
    char* out = mulk_nosql_next_slot();
    if (td < 0 || td >= MULK_DYNO_MAX_TABLES || !mulk_dyno_tables[td].open || !pk || !sk) return out;
    MulkDynoTable* t = &mulk_dyno_tables[td];
    for (int i = 0; i < MULK_DYNO_MAX_ITEMS; ++i) {
        if (t->items[i].in_use && strcmp(t->items[i].pk, pk) == 0 && strcmp(t->items[i].sk, sk) == 0) {
            snprintf(out, 2048u, "%s", t->items[i].attrs_json);
            return out;
        }
    }
    return out;
}

MULK_NOSQL_UNUSED static inline const char* mulk_dynamo_query_pk_prefix(
    int64_t td, const char* pk, const char* sk_prefix
) {
    char* out = mulk_nosql_next_slot();
    if (td < 0 || td >= MULK_DYNO_MAX_TABLES || !mulk_dyno_tables[td].open || !pk) return out;
    MulkDynoTable* t = &mulk_dyno_tables[td];
    const char* pref = sk_prefix ? sk_prefix : "";
    size_t plen = strlen(pref);
    size_t pos = 0;
    for (int i = 0; i < MULK_DYNO_MAX_ITEMS; ++i) {
        if (!t->items[i].in_use || strcmp(t->items[i].pk, pk) != 0) continue;
        if (plen == 0 || strncmp(t->items[i].sk, pref, plen) == 0) {
            int n = snprintf(out + pos, 2048u - pos, "%s%s=%s", pos > 0 ? "|" : "", t->items[i].sk, t->items[i].attrs_json);
            if (n > 0 && pos + (size_t)n < 2048u) pos += (size_t)n;
        }
    }
    return out;
}

MULK_NOSQL_UNUSED static inline int64_t mulk_dynamo_delete_item(int64_t td, const char* pk, const char* sk) {
    if (td < 0 || td >= MULK_DYNO_MAX_TABLES || !mulk_dyno_tables[td].open || !pk || !sk) return -1;
    MulkDynoTable* t = &mulk_dyno_tables[td];
    for (int i = 0; i < MULK_DYNO_MAX_ITEMS; ++i) {
        if (t->items[i].in_use && strcmp(t->items[i].pk, pk) == 0 && strcmp(t->items[i].sk, sk) == 0) {
            t->items[i].in_use = 0;
            mulk_dyno_push_stream(t, "REMOVE", pk, sk);
            return 1;
        }
    }
    return 0;
}

MULK_NOSQL_UNUSED static inline const char* mulk_dynamo_stream_poll(int64_t td, int64_t since_seq) {
    char* out = mulk_nosql_next_slot();
    if (td < 0 || td >= MULK_DYNO_MAX_TABLES || !mulk_dyno_tables[td].open) return out;
    MulkDynoTable* t = &mulk_dyno_tables[td];
    if (t->stream_seq <= since_seq) return out;
    int64_t start = since_seq + 1;
    int64_t earliest = t->stream_seq - (int64_t)MULK_DYNO_STREAM_CAP + 1;
    if (start < earliest) start = earliest;
    if (start < 1) start = 1;
    size_t pos = 0;
    for (int64_t s = start; s <= t->stream_seq; ++s) {
        size_t idx = (size_t)((s - 1) % MULK_DYNO_STREAM_CAP);
        int n = snprintf(out + pos, 2048u - pos, "%s%s", pos > 0 ? ";" : "", t->stream[idx]);
        if (n > 0 && pos + (size_t)n < 2048u) pos += (size_t)n;
    }
    return out;
}

MULK_NOSQL_UNUSED static inline int64_t mulk_dynamo_close(int64_t td) {
    if (td < 0 || td >= MULK_DYNO_MAX_TABLES || !mulk_dyno_tables[td].open) return -1;
    mulk_dyno_tables[td].open = 0;
    return 0;
}

#endif // MULK_NOSQL_RT_H
