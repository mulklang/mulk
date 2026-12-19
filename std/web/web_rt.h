// std/web/web_rt.h
// `mulk.web` Zero-GC 7-Layer Continuum Web Engine:
// 64 KiB RequestArena, Strict Anti-Smuggling HTTP/1.1 Parser, Dual-Tier Route Matcher,
// HTTP/2 Bounded Header Shield, 7 Security Headers + Deny-All CORS, RFC 9421 / SCITT,
// MOQT Track Framing, Durable Step WAL Journal & Virtual Actors
#ifndef MULK_WEB_RT_H
#define MULK_WEB_RT_H

#if defined(__linux__)
#ifndef _DEFAULT_SOURCE
#define _DEFAULT_SOURCE 1
#endif
#ifndef _GNU_SOURCE
#define _GNU_SOURCE 1
#endif
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif
#endif

#include "std/core/win_posix_compat.h"
#include "std/crypto/sha256_rt.h"
#include "std/crypto/pq_aead_rt.h"
#include "std/net/reactor_rt.h"
#include "std/net/tls_rt.h"
#include "std/web/ws_sse_rt.h"
#include "std/web/http_multi_rt.h"
#include <errno.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#if !defined(_WIN32) || defined(__MINGW32__) || defined(__MINGW64__)
#include <pthread.h>
#endif
#if defined(__APPLE__) || defined(__FreeBSD__)
#include <sys/event.h>
#elif defined(__linux__)
#include <sys/epoll.h>
#endif

#if defined(__GNUC__) || defined(__clang__)
#define MULK_WEB_UNUSED __attribute__((unused))
#else
#define MULK_WEB_UNUSED
#endif

#ifndef MULK_ROUTE_CAPTURE_DEFINED
#define MULK_ROUTE_CAPTURE_DEFINED 1
MULK_WEB_UNUSED static __thread int mulk_route_capture_on = 0;
MULK_WEB_UNUSED static __thread char mulk_route_capture_buf[65536] = {0};
MULK_WEB_UNUSED static __thread char* mulk_route_capture_dyn = NULL;
MULK_WEB_UNUSED static __thread size_t mulk_route_capture_dyn_len = 0;
MULK_WEB_UNUSED static __thread size_t mulk_route_capture_dyn_cap = 0;
MULK_WEB_UNUSED static __thread int mulk_route_capture_use_dyn = 0;
#endif

#ifndef MULK_ROUTE_CAPTURE_APPEND_DEFINED
#define MULK_ROUTE_CAPTURE_APPEND_DEFINED 1
MULK_WEB_UNUSED static inline void mulk_route_capture_reset(void) {
    mulk_route_capture_buf[0] = '\0';
    mulk_route_capture_dyn_len = 0;
    mulk_route_capture_use_dyn = 0;
}
MULK_WEB_UNUSED static inline const char* mulk_route_capture_ptr(void) {
    return (mulk_route_capture_use_dyn && mulk_route_capture_dyn) ? mulk_route_capture_dyn : mulk_route_capture_buf;
}
MULK_WEB_UNUSED static inline size_t mulk_route_capture_len(void) {
    return (mulk_route_capture_use_dyn && mulk_route_capture_dyn) ? mulk_route_capture_dyn_len : strlen(mulk_route_capture_buf);
}
MULK_WEB_UNUSED static inline void mulk_route_capture_append(const char* s) {
    if (!s) return;
    size_t slen = strlen(s);
    if (!mulk_route_capture_use_dyn) {
        size_t cur = strlen(mulk_route_capture_buf);
        size_t sep = (cur > 0u) ? 1u : 0u;
        if (cur + sep + slen + 1u <= sizeof(mulk_route_capture_buf)) {
            if (sep) mulk_route_capture_buf[cur++] = '\n';
            if (slen > 0u) memcpy(mulk_route_capture_buf + cur, s, slen);
            mulk_route_capture_buf[cur + slen] = '\0';
            return;
        }
#ifndef MULK_FREESTANDING
        size_t need = cur + sep + slen + 1u;
        if (need <= (size_t)16777216u) {
            size_t ncap = mulk_route_capture_dyn_cap ? mulk_route_capture_dyn_cap : 131072u;
            while (ncap < need && ncap < (size_t)16777216u) ncap *= 2u;
            if (ncap < need) ncap = need;
            char* nb = (char*)realloc(mulk_route_capture_dyn, ncap);
            if (nb) {
                mulk_route_capture_dyn = nb;
                mulk_route_capture_dyn_cap = ncap;
                if (cur > 0u) memcpy(mulk_route_capture_dyn, mulk_route_capture_buf, cur);
                if (sep) mulk_route_capture_dyn[cur++] = '\n';
                if (slen > 0u) memcpy(mulk_route_capture_dyn + cur, s, slen);
                mulk_route_capture_dyn[cur + slen] = '\0';
                mulk_route_capture_dyn_len = cur + slen;
                mulk_route_capture_use_dyn = 1;
                return;
            }
        }
#endif
        if (cur > 0u && cur + 2u < sizeof(mulk_route_capture_buf)) {
            mulk_route_capture_buf[cur++] = '\n';
            mulk_route_capture_buf[cur] = '\0';
        }
        size_t rem = sizeof(mulk_route_capture_buf) - cur;
        if (rem > 1u) {
            size_t cpy = (slen < rem) ? slen : (rem - 1u);
            if (cpy > 0u) memcpy(mulk_route_capture_buf + cur, s, cpy);
            mulk_route_capture_buf[cur + cpy] = '\0';
        }
        return;
    }
#ifndef MULK_FREESTANDING
    size_t cur = mulk_route_capture_dyn_len;
    size_t sep = (cur > 0u) ? 1u : 0u;
    size_t need = cur + sep + slen + 1u;
    if (need > (size_t)16777216u) need = (size_t)16777216u;
    if (need > mulk_route_capture_dyn_cap) {
        size_t ncap = mulk_route_capture_dyn_cap ? mulk_route_capture_dyn_cap : 131072u;
        while (ncap < need && ncap < (size_t)16777216u) ncap *= 2u;
        if (ncap < need) ncap = need;
        char* nb = (char*)realloc(mulk_route_capture_dyn, ncap);
        if (!nb) return;
        mulk_route_capture_dyn = nb;
        mulk_route_capture_dyn_cap = ncap;
    }
    size_t avail = mulk_route_capture_dyn_cap - cur;
    if (sep && avail > 1u) { mulk_route_capture_dyn[cur++] = '\n'; avail--; }
    if (avail > 1u) {
        size_t cpy = (slen < avail) ? slen : (avail - 1u);
        if (cpy > 0u) memcpy(mulk_route_capture_dyn + cur, s, cpy);
        mulk_route_capture_dyn[cur + cpy] = '\0';
        mulk_route_capture_dyn_len = cur + cpy;
    }
#endif
}
#endif

MULK_WEB_UNUSED static __thread char mulk_req_path_buf[1024] = "";
MULK_WEB_UNUSED static __thread char mulk_req_query_buf[4096] = "";
MULK_WEB_UNUSED static __thread char mulk_req_body_buf[65536] = "";
MULK_WEB_UNUSED static __thread char* mulk_req_body_dyn = NULL;
MULK_WEB_UNUSED static __thread size_t mulk_req_body_dyn_cap = 0;
MULK_WEB_UNUSED static __thread size_t mulk_req_body_dyn_len = 0;
MULK_WEB_UNUSED static __thread int mulk_req_body_use_dyn = 0;
MULK_WEB_UNUSED static __thread char mulk_req_headers_buf[8192] = "";
MULK_WEB_UNUSED static __thread int mulk_web_req_status = 0;
MULK_WEB_UNUSED static __thread char mulk_web_resp_ctype[128] = "";
MULK_WEB_UNUSED static __thread char mulk_web_resp_custom_headers[4096] = "";
MULK_WEB_UNUSED static __thread void* mulk_web_active_conn = NULL;
MULK_WEB_UNUSED static __thread int mulk_web_stream_active = 0;
MULK_WEB_UNUSED static __thread const char* mulk_web_active_rx_backend = "poll";

static inline void mulk_req_body_reset(void) {
    mulk_req_body_buf[0] = '\0';
    mulk_req_body_dyn_len = 0;
    mulk_req_body_use_dyn = 0;
}

static inline void mulk_req_body_append_bytes(const char* data, size_t len) {
    if (!data || len == 0u) return;
    if (!mulk_req_body_use_dyn) {
        size_t cur = strlen(mulk_req_body_buf);
        if (cur + len + 1u <= sizeof(mulk_req_body_buf)) {
            memcpy(mulk_req_body_buf + cur, data, len);
            mulk_req_body_buf[cur + len] = '\0';
            return;
        }
        size_t need = cur + len + 1u;
        if (need <= (size_t)16777216u) {
            size_t ncap = mulk_req_body_dyn_cap ? mulk_req_body_dyn_cap : 131072u;
            while (ncap < need && ncap < (size_t)16777216u) ncap *= 2u;
            if (ncap < need) ncap = need;
            char* nb = (char*)realloc(mulk_req_body_dyn, ncap);
            if (nb) {
                mulk_req_body_dyn = nb;
                mulk_req_body_dyn_cap = ncap;
                if (cur > 0u) memcpy(mulk_req_body_dyn, mulk_req_body_buf, cur);
                memcpy(mulk_req_body_dyn + cur, data, len);
                mulk_req_body_dyn[cur + len] = '\0';
                mulk_req_body_dyn_len = cur + len;
                mulk_req_body_use_dyn = 1;
                return;
            }
        }
        size_t rem = sizeof(mulk_req_body_buf) - cur;
        if (rem > 1u) {
            size_t cpy = (len < rem) ? len : (rem - 1u);
            memcpy(mulk_req_body_buf + cur, data, cpy);
            mulk_req_body_buf[cur + cpy] = '\0';
        }
        return;
    }
    size_t cur = mulk_req_body_dyn_len;
    size_t need = cur + len + 1u;
    if (need > (size_t)16777216u) need = (size_t)16777216u;
    if (need > mulk_req_body_dyn_cap) {
        size_t ncap = mulk_req_body_dyn_cap ? mulk_req_body_dyn_cap : 131072u;
        while (ncap < need && ncap < (size_t)16777216u) ncap *= 2u;
        if (ncap < need) ncap = need;
        char* nb = (char*)realloc(mulk_req_body_dyn, ncap);
        if (!nb) return;
        mulk_req_body_dyn = nb;
        mulk_req_body_dyn_cap = ncap;
    }
    size_t avail = mulk_req_body_dyn_cap - cur;
    if (avail > 1u) {
        size_t cpy = (len < avail) ? len : (avail - 1u);
        memcpy(mulk_req_body_dyn + cur, data, cpy);
        mulk_req_body_dyn[cur + cpy] = '\0';
        mulk_req_body_dyn_len = cur + cpy;
    }
}

static inline void mulk_req_body_set(const char* data, size_t len) {
    mulk_req_body_reset();
    mulk_req_body_append_bytes(data, len);
}

#define MULK_WEB_ARENA_CAP 65536
MULK_WEB_UNUSED static __thread uint8_t mulk_web_req_arena[MULK_WEB_ARENA_CAP];
MULK_WEB_UNUSED static __thread size_t mulk_web_req_used = 0;

typedef struct {
    int in_use;
    char method[16];
    char pattern[128];
    char body[512];
    int status;
    int is_static;
    int is_ws;
    int is_sse;
    int is_durable;
    int is_idempotent;
    int has_receipt;
    int64_t sse_stream;
    void (*handler)(void);
} MulkWebRoute;

#define MULK_WEB_STATIC_ROUTES 64
MULK_WEB_UNUSED static MulkWebRoute mulk_web_routes_static[MULK_WEB_STATIC_ROUTES];
MULK_WEB_UNUSED static MulkWebRoute* mulk_web_routes = mulk_web_routes_static;
MULK_WEB_UNUSED static int mulk_web_route_cap = MULK_WEB_STATIC_ROUTES;
#define MULK_WEB_MAX_ROUTES mulk_web_route_cap
MULK_WEB_UNUSED static char mulk_web_allowed_origins[8][128];
MULK_WEB_UNUSED static int mulk_web_allowed_origin_count = 0;
MULK_WEB_UNUSED static int64_t mulk_web_reactor_handle = -1;

typedef struct {
    int in_use;
    char step_name[128];
    char result[256];
} MulkDurableStep;

MULK_WEB_UNUSED static MulkDurableStep mulk_durable_steps[32];

typedef struct {
    int in_use;
    char actor_key[64];
    int64_t counter;
    char state[128];
} MulkVirtualActor;

MULK_WEB_UNUSED static MulkVirtualActor mulk_virtual_actors[32];
MULK_WEB_UNUSED static __thread char mulk_web_resp_buf[4][8192];
MULK_WEB_UNUSED static int mulk_web_resp_slot = 0;

MULK_WEB_UNUSED static inline int mulk_web_ensure_routes(int min_cap) {
    if (min_cap <= mulk_web_route_cap) return 1;
#ifdef MULK_NO_HEAP
    return 0;
#else
    int new_cap = mulk_web_route_cap * 2;
    while (new_cap < min_cap) new_cap *= 2;
    if (new_cap > 4096) new_cap = 4096;
    if (new_cap < min_cap) return 0;
    MulkWebRoute* next = (MulkWebRoute*)calloc((size_t)new_cap, sizeof(MulkWebRoute));
    if (!next) return 0;
    memcpy(next, mulk_web_routes, (size_t)mulk_web_route_cap * sizeof(MulkWebRoute));
    if (mulk_web_routes != mulk_web_routes_static) {
        free(mulk_web_routes);
    }
    mulk_web_routes = next;
    mulk_web_route_cap = new_cap;
    return 1;
#endif
}

MULK_WEB_UNUSED static inline int mulk_web_count_routes(void) {
    int n = 0;
    for (int i = 0; i < mulk_web_route_cap; ++i) {
        if (mulk_web_routes[i].in_use) n++;
    }
    return n;
}

MULK_WEB_UNUSED static inline void mulk_web_arena_reset(void) {
    mulk_web_req_used = 0;
}

MULK_WEB_UNUSED static inline int64_t mulk_web_arena_alloc(int64_t bytes) {
    if (bytes <= 0 || mulk_web_req_used + (size_t)bytes > MULK_WEB_ARENA_CAP) return -1;
    size_t off = mulk_web_req_used;
    mulk_web_req_used += (size_t)bytes;
    return (int64_t)off;
}

MULK_WEB_UNUSED static inline int64_t mulk_web_arena_remaining(void) {
    return (int64_t)(MULK_WEB_ARENA_CAP - mulk_web_req_used);
}

MULK_WEB_UNUSED static inline void mulk_web_cors_allow_origin(const char* origin) {
    if (!origin || !origin[0] || mulk_web_allowed_origin_count >= 8) return;
    snprintf(mulk_web_allowed_origins[mulk_web_allowed_origin_count++], 128, "%s", origin);
}

MULK_WEB_UNUSED static inline int64_t mulk_web_cors_check_origin(const char* origin) {
    if (!origin || !origin[0]) return 0;
    for (int i = 0; i < mulk_web_allowed_origin_count; ++i) {
        if (strcmp(mulk_web_allowed_origins[i], origin) == 0) return 1;
    }
    return 0; /* Deny-all CORS by default */
}

MULK_WEB_UNUSED static inline int64_t mulk_web_register_native_route(
    const char* method, const char* pattern, int64_t status, const char* body,
    int is_ws, int is_sse, int is_durable, int is_idempotent, int has_receipt,
    void (*handler)(void)
) {
    const char* m = method ? method : "GET";
    const char* p = pattern ? pattern : "/";
    for (int i = 0; i < MULK_WEB_MAX_ROUTES; ++i) {
        if (mulk_web_routes[i].in_use &&
            strcmp(mulk_web_routes[i].method, m) == 0 &&
            strcmp(mulk_web_routes[i].pattern, p) == 0) {
            mulk_web_routes[i].status = (int)(status > 0 ? status : 200);
            if (body && body[0]) snprintf(mulk_web_routes[i].body, 512, "%s", body);
            if (handler) mulk_web_routes[i].handler = handler;
            return (int64_t)i;
        }
    }
    for (int pass = 0; pass < 2; ++pass) {
        if (pass == 1 && !mulk_web_ensure_routes(mulk_web_route_cap + 1)) return -1;
        for (int i = 0; i < mulk_web_route_cap; ++i) {
            if (!mulk_web_routes[i].in_use) {
                memset(&mulk_web_routes[i], 0, sizeof(MulkWebRoute));
                mulk_web_routes[i].in_use = 1;
                snprintf(mulk_web_routes[i].method, 16, "%s", method ? method : "GET");
                snprintf(mulk_web_routes[i].pattern, 128, "%s", pattern ? pattern : "/");
                mulk_web_routes[i].status = (int)(status > 0 ? status : 200);
                snprintf(mulk_web_routes[i].body, 512, "%s", body ? body : "");
                mulk_web_routes[i].is_static = (pattern && strchr(pattern, '{') == NULL) ? 1 : 0;
                mulk_web_routes[i].is_ws = is_ws;
                mulk_web_routes[i].is_sse = is_sse;
                mulk_web_routes[i].is_durable = is_durable;
                mulk_web_routes[i].is_idempotent = is_idempotent;
                mulk_web_routes[i].has_receipt = has_receipt;
                mulk_web_routes[i].sse_stream = is_sse ? mulk_sse_stream_open(pattern ? pattern : "/events") : -1;
                if (is_sse && mulk_web_routes[i].sse_stream >= 0) {
                    (void)mulk_sse_publish(
                        mulk_web_routes[i].sse_stream,
                        "ready",
                        (body && body[0]) ? body : "{\"stream\":\"ready\"}",
                        2500
                    );
                }
                mulk_web_routes[i].handler = handler;
                return (int64_t)i;
            }
        }
    }
    return -1;
}

MULK_WEB_UNUSED static inline int64_t mulk_web_register_route(const char* method, const char* pattern, int64_t status, const char* body) {
    int is_ws = (method && strcmp(method, "WS") == 0) ? 1 : 0;
    int is_sse = (method && strcmp(method, "SSE") == 0) ? 1 : 0;
    return mulk_web_register_native_route(method, pattern, status, body, is_ws, is_sse, 0, 1, 0, NULL);
}

/* Match /v2/fleet/{fleetId}/live against /v2/fleet/bot42/live */
MULK_WEB_UNUSED static inline int mulk_web_pattern_match(const char* pat, const char* path) {
    if (!pat || !path) return 0;
    if (strcmp(pat, path) == 0) return 1;
    const char* pp = pat;
    const char* rp = path;
    while (*pp && *rp) {
        if (*pp == '{') {
            if (strncmp(pp, "{*", 2) == 0) return 1; /* Wildcard tail */
            while (*pp && *pp != '}') pp++;
            if (*pp == '}') pp++;
            while (*rp && *rp != '/') rp++;
        } else {
            if (*pp != *rp) return 0;
            pp++;
            rp++;
        }
    }
    return (*pp == '\0' && *rp == '\0');
}

MULK_WEB_UNUSED static inline int mulk_web_strncasecmp(const char* a, const char* b, size_t n) {
    for (size_t i = 0; i < n; ++i) {
        unsigned char ca = (unsigned char)a[i];
        unsigned char cb = (unsigned char)b[i];
        if (ca >= 'A' && ca <= 'Z') ca = (unsigned char)(ca + ('a' - 'A'));
        if (cb >= 'A' && cb <= 'Z') cb = (unsigned char)(cb + ('a' - 'A'));
        if (ca != cb) return (int)ca - (int)cb;
        if (ca == '\0') return 0;
    }
    return 0;
}

static inline void mulk_web_json_escape(const char* in, char* out, size_t cap) {
    if (!out || cap == 0u) return;
    if (!in) {
        out[0] = '\0';
        return;
    }
    size_t w = 0u;
    for (size_t i = 0u; in[i] && w + 3u < cap; ++i) {
        unsigned char c = (unsigned char)in[i];
        if (c == '"' || c == '\\') {
            out[w++] = '\\';
            out[w++] = (char)c;
        } else if (c == '\n') {
            out[w++] = '\\';
            out[w++] = 'n';
        } else if (c == '\t') {
            out[w++] = '\\';
            out[w++] = 't';
        } else if (c >= 0x20u) {
            out[w++] = (char)c;
        }
    }
    out[w] = '\0';
}

static inline const char* mulk_web_status_text(int status) {
    switch (status) {
        case 200: return "OK";
        case 201: return "Created";
        case 204: return "No Content";
        case 400: return "Bad Request";
        case 401: return "Unauthorized";
        case 403: return "Forbidden";
        case 404: return "Not Found";
        case 409: return "Conflict";
        case 429: return "Too Many Requests";
        case 500: return "Internal Server Error";
        default: return "OK";
    }
}

/* Strict anti-smuggling HTTP/1.1 parser:
 * Returns 200 if framing is clean, 400 if smuggling attempt detected:
 * - Duplicate Content-Length or invalid/negative Content-Length
 * - Simultaneous Content-Length + Transfer-Encoding
 * - obs-fold (line starting with space/tab)
 * - Whitespace before header colon (`Name : val`) or bare CR injection
 */
MULK_WEB_UNUSED static inline int64_t mulk_web_validate_h1_request(const char* raw_req) {
    if (!raw_req || !raw_req[0]) return 400;
    const char* header_end = strstr(raw_req, "\r\n\r\n");
    if (!header_end) {
        header_end = strstr(raw_req, "\n\n");
    }
    size_t hdr_len = header_end ? (size_t)(header_end - raw_req) : strlen(raw_req);
    if (hdr_len > 16384) return 400;

    int seen_cl = 0;
    int seen_te = 0;
    int line_no = 0;
    size_t pos = 0;
    while (pos < hdr_len) {
        size_t line_start = pos;
        while (pos < hdr_len && raw_req[pos] != '\n') pos++;
        size_t line_end = pos;
        if (line_end > line_start && raw_req[line_end - 1] == '\r') line_end--;
        if (pos < hdr_len && raw_req[pos] == '\n') pos++;

        size_t len = line_end - line_start;
        if (len == 0) break;
        const char* line = raw_req + line_start;
        if (memchr(line, '\r', len) != NULL) return 400;

        if (line_no == 0) {
            /* Must look like METHOD /path HTTP/1.x */
            const char* sp1 = (const char*)memchr(line, ' ', len);
            if (!sp1 || sp1 == line) return 400;
            size_t rem = len - (size_t)(sp1 + 1 - line);
            const char* sp2 = (const char*)memchr(sp1 + 1, ' ', rem);
            if (!sp2 || sp2 == sp1 + 1) return 400;
            line_no++;
            continue;
        }
        line_no++;

        /* Reject obs-fold */
        if (line[0] == ' ' || line[0] == '\t') return 400;

        /* Find colon and reject whitespace before colon */
        const char* colon = (const char*)memchr(line, ':', len);
        if (!colon || colon == line) return 400;
        if (colon[-1] == ' ' || colon[-1] == '\t') return 400;

        size_t name_len = (size_t)(colon - line);
        if (name_len == 14 && mulk_web_strncasecmp(line, "Content-Length", 14) == 0) {
            seen_cl++;
            if (seen_cl > 1) return 400;
            const char* v = colon + 1;
            const char* vend = line + len;
            while (v < vend && (*v == ' ' || *v == '\t')) v++;
            if (v >= vend) return 400;
            for (const char* p = v; p < vend; ++p) {
                if (*p == ' ' || *p == '\t') continue;
                if (*p < '0' || *p > '9') return 400;
            }
        } else if (name_len == 17 && mulk_web_strncasecmp(line, "Transfer-Encoding", 17) == 0) {
            seen_te++;
        }
        if (seen_cl > 0 && seen_te > 0) return 400;
    }
    return (line_no >= 1) ? 200 : 400;
}

/* HTTP/2 HPACK & header count bomb shield */
MULK_WEB_UNUSED static inline int64_t mulk_web_h2_check_bounds(int64_t header_count, int64_t decompressed_bytes) {
    if (header_count > 100 || decompressed_bytes > 65536 || header_count < 0 || decompressed_bytes < 0) {
        return 431; /* ENHANCE_YOUR_CALM / Request Header Fields Too Large */
    }
    return 200;
}

static inline MulkWebRoute* mulk_web_match_route(const char* method, const char* path);

static inline int mulk_web_format_http_response_ka(
    char* out, size_t cap, const char* version, int status, const char* status_txt,
    const char* rx_backend, const char* receipt, const char* body, int include_len,
    int keep_alive, int ka_timeout_s, int ka_max
) {
    const char* ver = (version && version[0] && !strchr(version, '\r') && !strchr(version, '\n')) ? version : "HTTP/1.1";
    const char* b = body ? body : "{\"ok\":true}";
    int is_html = (strncmp(b, "<!DOCTYPE", 9) == 0 || strncmp(b, "<html", 5) == 0 || strncmp(b, "<HTML", 5) == 0);
    const char* ctype = mulk_web_resp_ctype[0] ? mulk_web_resp_ctype : (is_html ? "text/html; charset=utf-8" : "application/json");
    const char* csp = is_html ? "default-src 'self' 'unsafe-inline'" : "default-src 'none'";
    const char* xhdrs = mulk_web_resp_custom_headers[0] ? mulk_web_resp_custom_headers : "";
    if (include_len) {
        if (keep_alive) {
            return snprintf(
                out, cap,
                "%s %d %s\r\n"
                "Strict-Transport-Security: max-age=63072000; includeSubDomains\r\n"
                "Content-Security-Policy: %s\r\n"
                "X-Content-Type-Options: nosniff\r\n"
                "X-Frame-Options: DENY\r\n"
                "Referrer-Policy: no-referrer\r\n"
                "Permissions-Policy: geolocation=(), microphone=()\r\n"
                "Cache-Control: no-store\r\n"
                "Alt-Svc: h3=\":443\"; ma=86400\r\n"
                "X-Mulk-Http-Version: %s\r\n"
                "X-Mulk-Reactor: %s\r\n"
                "X-SCITT-Receipt: %s\r\n"
                "%sContent-Type: %s\r\n"
                "Content-Length: %zu\r\n"
                "Connection: keep-alive\r\n"
                "Keep-Alive: timeout=%d, max=%d\r\n"
                "\r\n%s",
                ver, status, status_txt, csp, ver,
                rx_backend ? rx_backend : "poll",
                receipt ? receipt : "none",
                xhdrs, ctype, strlen(b), ka_timeout_s > 0 ? ka_timeout_s : 5, ka_max > 0 ? ka_max : 100, b
            );
        }
        return snprintf(
            out, cap,
            "%s %d %s\r\n"
            "Strict-Transport-Security: max-age=63072000; includeSubDomains\r\n"
            "Content-Security-Policy: %s\r\n"
            "X-Content-Type-Options: nosniff\r\n"
            "X-Frame-Options: DENY\r\n"
            "Referrer-Policy: no-referrer\r\n"
            "Permissions-Policy: geolocation=(), microphone=()\r\n"
            "Cache-Control: no-store\r\n"
            "Alt-Svc: h3=\":443\"; ma=86400\r\n"
            "X-Mulk-Http-Version: %s\r\n"
            "X-Mulk-Reactor: %s\r\n"
            "X-SCITT-Receipt: %s\r\n"
            "%sContent-Type: %s\r\n"
            "Content-Length: %zu\r\n"
            "Connection: close\r\n"
            "\r\n%s",
            ver, status, status_txt, csp, ver,
            rx_backend ? rx_backend : "poll",
            receipt ? receipt : "none",
            xhdrs, ctype, strlen(b), b
        );
    }
    return snprintf(
        out, cap,
        "%s %d %s\r\n"
        "Strict-Transport-Security: max-age=63072000; includeSubDomains\r\n"
        "Content-Security-Policy: %s\r\n"
        "X-Content-Type-Options: nosniff\r\n"
        "X-Frame-Options: DENY\r\n"
        "Referrer-Policy: no-referrer\r\n"
        "Permissions-Policy: geolocation=(), microphone=()\r\n"
        "Cache-Control: no-store\r\n"
        "Alt-Svc: h3=\":443\"; ma=86400\r\n"
        "X-Mulk-Http-Version: %s\r\n"
        "%sContent-Type: %s\r\n"
        "\r\n%s",
        ver, status, status_txt, csp, ver, xhdrs, ctype, b
    );
}

static inline int mulk_web_format_http_response(
    char* out, size_t cap, const char* version, int status, const char* status_txt,
    const char* rx_backend, const char* receipt, const char* body, int include_len
) {
    return mulk_web_format_http_response_ka(
        out, cap, version, status, status_txt, rx_backend, receipt, body, include_len, 0, 5, 100
    );
}

static inline int mulk_web_builtin_health(
    const char* method, const char* path, const char* rx_backend, int workers, int routes,
    int* out_status, char* out_body, size_t cap
) {
    if (!method || !path || strcmp(method, "GET") != 0) return 0;
    if (strcmp(path, "/healthz") == 0) {
        if (out_status) *out_status = 200;
        snprintf(out_body, cap, "{\"status\":\"ok\",\"reactor\":\"%s\"}", rx_backend ? rx_backend : "poll");
        return 1;
    }
    if (strcmp(path, "/readyz") == 0) {
        if (out_status) *out_status = 200;
        snprintf(out_body, cap, "{\"status\":\"ready\",\"routes\":%d,\"workers\":%d}", routes, workers);
        return 1;
    }
    return 0;
}

/* In-memory zero-socket dispatch executing strict parser -> router -> 7 strict security headers */
MULK_WEB_UNUSED static inline const char* mulk_web_test_dispatch(const char* raw_req) {
    mulk_web_arena_reset();
    size_t slot = __atomic_fetch_add(&mulk_web_resp_slot, 1u, __ATOMIC_RELAXED) % 4u;
    char* out = mulk_web_resp_buf[slot];
    out[0] = '\0';

    if (mulk_web_validate_h1_request(raw_req) != 200) {
        snprintf(
            out, 8192,
            "HTTP/1.1 400 Bad Request\r\n"
            "Connection: close\r\n"
            "X-Content-Type-Options: nosniff\r\n"
            "\r\n{\"error\":\"malformed_http_framing\"}"
        );
        return out;
    }

    char method[16] = {0};
    char path[256] = {0};
    char ver[32] = "HTTP/1.1";
    sscanf(raw_req, "%15s %255s %31s", method, path, ver);
    char* qm = strchr(path, '?');
    if (qm) *qm = '\0';

    const MulkWebRoute* matched = mulk_web_match_route(method, path);
    int status = matched ? matched->status : 404;
    char health_body[256];
    const char* body = matched ? matched->body : "{\"error\":\"not_found\"}";
    if (!matched && mulk_web_builtin_health(method, path, "memory", 1, mulk_web_count_routes(), &status, health_body, sizeof(health_body))) {
        body = health_body;
    }
    const char* status_txt = mulk_web_status_text(status);

    (void)mulk_web_format_http_response(out, 8192u, ver, status, status_txt, NULL, NULL, body, 0);
    return out;
}

MULK_WEB_UNUSED static inline const char* mulk_web_dispatch_versioned(
    const char* proto_offers, const char* method, const char* path, const char* authority
) {
    char* out = mulk_ws_next_slot();
    const char* negotiated = mulk_hm_negotiate_proto(proto_offers);
    const char* m = (method && method[0]) ? method : "GET";
    const char* p = (path && path[0]) ? path : "/";
    const char* auth = (authority && authority[0]) ? authority : "localhost";

    const MulkWebRoute* matched = mulk_web_match_route(m, p);
    int status = matched ? matched->status : 404;
    const char* status_txt = mulk_web_status_text(status);
    const char* body = matched ? matched->body : "{\"error\":\"not_found\"}";

    if (strcmp(negotiated, "err") == 0) {
        snprintf(out, 4096u, "err|unsupported_protocol");
        return out;
    }
    if (strcmp(negotiated, "h2") == 0 || strcmp(negotiated, "h2c") == 0) {
        const char* data_hex = mulk_hm_h2_encode_frame_hex(0, 1, 1, body);
        snprintf(
            out, 4096u,
            "proto=HTTP/2.0|alpn=%s|status=%d|frames=SETTINGS+HEADERS+DATA|hex=%s|body=%s",
            negotiated, status, data_hex, body
        );
        return out;
    }
    if (strcmp(negotiated, "h3") == 0) {
        const char* qpack_hex = mulk_hm_h3_encode_headers_hex(m, p, auth);
        snprintf(
            out, 4096u,
            "proto=HTTP/3.0|alpn=h3|status=%d|alt_svc=h3=\":443\"; ma=86400|qpack_hex=%s|body=%s",
            status, qpack_hex, body
        );
        return out;
    }
    char ver_label[32];
    const char* custom_label = mulk_hm_lookup_label(negotiated);
    if (strncmp(negotiated, "http/", 5) == 0) {
        snprintf(ver_label, sizeof(ver_label), "HTTP/%s", negotiated + 5);
    } else if (negotiated[0] == 'h' && negotiated[1] >= '0' && negotiated[1] <= '9') {
        snprintf(ver_label, sizeof(ver_label), "HTTP/%s.0", negotiated + 1);
    } else if (custom_label && custom_label[0]) {
        snprintf(ver_label, sizeof(ver_label), "%s", custom_label);
    } else {
        snprintf(ver_label, sizeof(ver_label), "HTTP/1.1");
    }
    (void)mulk_web_format_http_response(out, 4096u, ver_label, status, status_txt, NULL, NULL, body, 0);
    return out;
}

MULK_WEB_UNUSED static inline const char* mulk_web_scitt_receipt(const char* endpoint_name, const char* payload) {
    char combined[512];
    snprintf(combined, sizeof(combined), "scitt:v1:%s:%s", endpoint_name ? endpoint_name : "", payload ? payload : "");
    return mulk_sha256_hex(combined);
}

MULK_WEB_UNUSED static inline int64_t mulk_web_verify_agent_rfc9421(
    const char* method, const char* path, const char* sig_hex, const char* secret_key
) {
    if (!sig_hex || !secret_key) return 0;
    char msg[256];
    snprintf(msg, sizeof(msg), "%s:%s", method ? method : "", path ? path : "");
    uint8_t mac[32];
    mulk_hmac_sha256((const uint8_t*)secret_key, strlen(secret_key), (const uint8_t*)msg, strlen(msg), mac);
    char expected[65];
    mulk_hex_encode(mac, 32, expected);
    if (strlen(sig_hex) != 64) return 0;
    uint8_t diff = 0;
    for (size_t i = 0; i < 64; ++i) {
        diff |= (uint8_t)(expected[i] ^ sig_hex[i]);
    }
    return diff == 0 ? 1 : 0;
}

MULK_WEB_UNUSED static inline const char* mulk_web_moq_pack_object(const char* track, int64_t seq, const char* payload) {
    size_t slot = __atomic_fetch_add(&mulk_web_resp_slot, 1u, __ATOMIC_RELAXED) % 4u;
    char* out = mulk_web_resp_buf[slot];
    snprintf(out, 4096, "MOQT|track=%s|seq=%lld|len=%zu|data=%s",
        track ? track : "default", (long long)seq, payload ? strlen(payload) : 0, payload ? payload : "");
    return out;
}

MULK_WEB_UNUSED static inline int64_t mulk_web_durable_step(const char* step_name, const char* val) {
    if (!step_name) return -1;
    for (int i = 0; i < 32; ++i) {
        if (mulk_durable_steps[i].in_use && strcmp(mulk_durable_steps[i].step_name, step_name) == 0) {
            return 1; /* Replayed deterministically from step journal */
        }
    }
    for (int i = 0; i < 32; ++i) {
        if (!mulk_durable_steps[i].in_use) {
            mulk_durable_steps[i].in_use = 1;
            snprintf(mulk_durable_steps[i].step_name, 128, "%s", step_name);
            snprintf(mulk_durable_steps[i].result, 256, "%s", val ? val : "");
            return 0; /* Newly executed and journaled */
        }
    }
    return -1;
}

MULK_WEB_UNUSED static inline int64_t mulk_web_actor_send(const char* actor_key, int64_t delta, const char* tag) {
    if (!actor_key) return -1;
    for (int i = 0; i < 32; ++i) {
        if (mulk_virtual_actors[i].in_use && strcmp(mulk_virtual_actors[i].actor_key, actor_key) == 0) {
            mulk_virtual_actors[i].counter += delta;
            if (tag) snprintf(mulk_virtual_actors[i].state, 128, "%s", tag);
            return mulk_virtual_actors[i].counter;
        }
    }
    for (int i = 0; i < 32; ++i) {
        if (!mulk_virtual_actors[i].in_use) {
            mulk_virtual_actors[i].in_use = 1;
            snprintf(mulk_virtual_actors[i].actor_key, 64, "%s", actor_key);
            mulk_virtual_actors[i].counter = delta;
            if (tag) snprintf(mulk_virtual_actors[i].state, 128, "%s", tag);
            return mulk_virtual_actors[i].counter;
        }
    }
    return -1;
}

/* ============================================================================
 * 8. TLS 1.3 ALPN Policy Helper (simulation), OS Reactor & Live `mulk serve` Loop
 * ============================================================================ */

MULK_WEB_UNUSED static inline const char* mulk_web_alpn_select(const char* offers) {
    return mulk_hm_negotiate_proto(offers);
}

MULK_WEB_UNUSED static inline const char* mulk_web_tls13_handshake(
    const char* sni, const char* offers, int64_t zero_rtt, int64_t route_idempotent
) {
    char* out = mulk_ws_next_slot();
    if (!sni || !sni[0] || strlen(sni) > 253u || strchr(sni, ' ') || strchr(sni, '\r') || strchr(sni, '\n')) {
        snprintf(out, 4096u, "err|invalid_sni");
        return out;
    }
    const char* proto = mulk_web_alpn_select(offers);
    if (strcmp(proto, "err") == 0) {
        snprintf(out, 4096u, "err|alpn_mismatch");
        return out;
    }
    if (zero_rtt != 0 && route_idempotent == 0) {
        snprintf(out, 4096u, "err|0rtt_replay_blocked");
        return out;
    }
    snprintf(out, 4096u, "tls1.3|%s|ok", proto);
    return out;
}

MULK_WEB_UNUSED static inline int64_t mulk_web_reactor_open(void) {
    if (mulk_web_reactor_handle >= 0) return mulk_web_reactor_handle;
    mulk_web_reactor_handle = mulk_reactor_open();
    return mulk_web_reactor_handle;
}

MULK_WEB_UNUSED static inline int64_t mulk_web_reactor_poll(int64_t timeout_ms) {
    int64_t h = mulk_web_reactor_open();
    if (h < 0) return -1;
    return mulk_reactor_timer_ms(h, timeout_ms);
}

MULK_WEB_UNUSED static inline const char* mulk_web_reactor_backend(void) {
    int64_t h = mulk_web_reactor_open();
    if (h < 0) return "poll";
    return mulk_reactor_backend_name(h);
}

MULK_WEB_UNUSED static inline int64_t mulk_web_reactor_close(void) {
    if (mulk_web_reactor_handle < 0) return 0;
    int64_t rc = mulk_reactor_close(mulk_web_reactor_handle);
    mulk_web_reactor_handle = -1;
    return rc;
}

typedef struct {
    int fd;
    void* tls;
    int timeout_ms;
} MulkWebConn;

static inline ssize_t mulk_web_conn_recv(MulkWebConn* c, void* buf, size_t len) {
    if (!c || c->fd < 0) return -1;
#ifdef MULK_TLS_RT_H
    if (c->tls) return mulk_tls_read_conn((MulkTlsConn*)c->tls, buf, len);
#endif
    return mulk_compat_sock_recv(c->fd, buf, len, 0);
}

static inline ssize_t mulk_web_conn_send_all(MulkWebConn* c, const void* buf, size_t len) {
    if (!c || c->fd < 0) return -1;
#ifdef MULK_TLS_RT_H
    if (c->tls) return mulk_tls_write_all_conn((MulkTlsConn*)c->tls, buf, len);
#endif
    const uint8_t* p = (const uint8_t*)buf;
    size_t sent = 0;
    while (sent < len) {
        ssize_t n = mulk_compat_sock_send(c->fd, p + sent, len - sent, 0);
        if (n < 0) {
            if (mulk_compat_sock_last_eintr()) continue;
            return -1;
        }
        if (n == 0) break;
        sent += (size_t)n;
    }
    return (ssize_t)sent;
}

static inline int mulk_web_conn_wait_read(MulkWebConn* c, int timeout_ms) {
    if (!c || c->fd < 0) return -1;
#ifdef MULK_TLS_RT_H
    if (c->tls && mulk_tls_pending_conn((MulkTlsConn*)c->tls) > 0) return 1;
#endif
    return mulk_compat_sock_poll1(c->fd, POLLIN, timeout_ms, NULL);
}

MULK_WEB_UNUSED static inline int64_t mulk_web_stream_write(const char* chunk) {
    if (!chunk) chunk = "";
    size_t clen = strlen(chunk);
    MulkWebConn* conn = (MulkWebConn*)mulk_web_active_conn;
    if (!conn || conn->fd < 0) {
        mulk_route_capture_append(chunk);
        return (int64_t)clen;
    }
    if (!mulk_web_stream_active) {
        int st = (mulk_web_req_status >= 100 && mulk_web_req_status <= 599) ? mulk_web_req_status : 200;
        const char* st_txt = mulk_web_status_text(st);
        const char* ctype = mulk_web_resp_ctype[0] ? mulk_web_resp_ctype : "text/event-stream; charset=utf-8";
        const char* xhdrs = mulk_web_resp_custom_headers[0] ? mulk_web_resp_custom_headers : "";
        const char* rx = mulk_web_active_rx_backend ? mulk_web_active_rx_backend : "poll";
        char hdr[4608];
        int hl = snprintf(
            hdr, sizeof(hdr),
            "HTTP/1.1 %d %s\r\n"
            "Strict-Transport-Security: max-age=63072000; includeSubDomains\r\n"
            "X-Content-Type-Options: nosniff\r\n"
            "X-Frame-Options: DENY\r\n"
            "Referrer-Policy: no-referrer\r\n"
            "Cache-Control: no-cache\r\n"
            "X-Mulk-Http-Version: HTTP/1.1\r\n"
            "X-Mulk-Reactor: %s\r\n"
            "%sContent-Type: %s\r\n"
            "Transfer-Encoding: chunked\r\n"
            "Connection: close\r\n"
            "\r\n",
            st, st_txt, rx, xhdrs, ctype
        );
        if (hl <= 0 || mulk_web_conn_send_all(conn, hdr, (size_t)hl) < 0) return -1;
        mulk_web_stream_active = 1;
    }
    if (clen == 0u) return 0;
    char ch_hdr[32];
    int chl = snprintf(ch_hdr, sizeof(ch_hdr), "%zx\r\n", clen);
    if (chl <= 0 || mulk_web_conn_send_all(conn, ch_hdr, (size_t)chl) < 0) return -1;
    if (mulk_web_conn_send_all(conn, chunk, clen) < 0) return -1;
    if (mulk_web_conn_send_all(conn, "\r\n", 2u) < 0) return -1;
    return (int64_t)clen;
}

static inline void mulk_web_stream_finish(MulkWebConn* conn) {
    if (mulk_web_stream_active && conn && conn->fd >= 0) {
        (void)mulk_web_conn_send_all(conn, "0\r\n\r\n", 5u);
    }
}

static inline MulkWebRoute* mulk_web_match_route(const char* method, const char* path) {
    MulkWebRoute* matched = NULL;
    for (int pass = 0; pass < 2 && !matched; ++pass) {
        for (int i = 0; i < mulk_web_route_cap; ++i) {
            if (!mulk_web_routes[i].in_use) continue;
            if (pass == 0 && !mulk_web_routes[i].is_static) continue;
            if (pass == 1 && mulk_web_routes[i].is_static) continue;
            if (strcmp(mulk_web_routes[i].method, method) == 0 &&
                mulk_web_pattern_match(mulk_web_routes[i].pattern, path)) {
                matched = &mulk_web_routes[i];
                break;
            }
        }
    }
    return matched;
}

static inline size_t mulk_web_send_h2_conn(
    MulkWebConn* c, uint32_t stream_id, const char* body, int send_settings_ack, int send_goaway
) {
    uint8_t buf[65536];
    size_t off = 0;
    const uint8_t hpack_200 = 0x88u; /* RFC 7541 indexed :status 200 */
    const char* payload = (body && body[0]) ? body : "{\"http2\":\"ok\",\"alpn\":\"h2\"}";
    off += mulk_hm_h2_pack_raw(0x04u, 0x00u, 0u, NULL, 0u, buf + off, sizeof(buf) - off);
    if (send_settings_ack) {
        off += mulk_hm_h2_pack_raw(0x04u, 0x01u, 0u, NULL, 0u, buf + off, sizeof(buf) - off);
    }
    off += mulk_hm_h2_pack_raw(0x01u, 0x04u, stream_id, &hpack_200, 1u, buf + off, sizeof(buf) - off);
    off += mulk_hm_h2_pack_raw(
        0x00u, 0x01u, stream_id, (const uint8_t*)payload, strlen(payload), buf + off, sizeof(buf) - off
    );
    if (send_goaway) {
        uint8_t goaway[8] = {
            (uint8_t)((stream_id >> 24) & 0x7Fu), (uint8_t)((stream_id >> 16) & 0xFFu),
            (uint8_t)((stream_id >> 8) & 0xFFu), (uint8_t)(stream_id & 0xFFu),
            0, 0, 0, 0
        };
        off += mulk_hm_h2_pack_raw(0x07u, 0x00u, 0u, goaway, sizeof(goaway), buf + off, sizeof(buf) - off);
    }
    if (off > 0) (void)mulk_web_conn_send_all(c, buf, off);
    return off;
}

static inline size_t mulk_web_send_h2_response(int cli, uint32_t stream_id, const char* body, int send_settings_ack, int send_goaway) {
    MulkWebConn tmp = { cli, NULL, 5000 };
    return mulk_web_send_h2_conn(&tmp, stream_id, body, send_settings_ack, send_goaway);
}

static inline size_t mulk_web_append_json_escaped(char* dst, size_t cap, size_t pos, const char* s) {
    if (!dst || cap == 0u || !s) return pos;
    for (size_t i = 0u; s[i] && pos + 1u < cap; ++i) {
        unsigned char c = (unsigned char)s[i];
        if (c == '"' || c == '\\') {
            if (pos + 2u >= cap) break;
            dst[pos++] = '\\';
            dst[pos++] = (char)c;
        } else if (c == '\n') {
            if (pos + 2u >= cap) break;
            dst[pos++] = '\\';
            dst[pos++] = 'n';
        } else if (c == '\r') {
            if (pos + 2u >= cap) break;
            dst[pos++] = '\\';
            dst[pos++] = 'r';
        } else if (c == '\t') {
            if (pos + 2u >= cap) break;
            dst[pos++] = '\\';
            dst[pos++] = 't';
        } else if (c < 0x20u) {
            if (pos + 6u >= cap) break;
            static const char HEX[] = "0123456789abcdef";
            dst[pos++] = '\\';
            dst[pos++] = 'u';
            dst[pos++] = '0';
            dst[pos++] = '0';
            dst[pos++] = HEX[(c >> 4) & 0xFu];
            dst[pos++] = HEX[c & 0xFu];
        } else {
            dst[pos++] = (char)c;
        }
    }
    dst[pos < cap ? pos : cap - 1u] = '\0';
    return pos;
}

static inline size_t mulk_web_wrapped_json_needed(const char* method, const char* path, const char* s) {
    size_t n = 48u + (method ? strlen(method) * 2u : 8u) + (path ? strlen(path) * 2u : 8u);
    if (!s) return n;
    for (size_t i = 0u; s[i]; ++i) {
        unsigned char c = (unsigned char)s[i];
        if (c == '"' || c == '\\' || c == '\n' || c == '\r' || c == '\t') n += 2u;
        else if (c < 0x20u) n += 6u;
        else n += 1u;
    }
    return n + 1u;
}

static inline size_t mulk_web_format_wrapped_result(
    const char* method, const char* path, const char* cap_ptr, char* out_json, size_t cap
) {
    if (!out_json || cap == 0u) return 0u;
    size_t pos = 0u;
    const char* p1 = "{\"route\":\"";
    size_t l1 = strlen(p1);
    if (pos + l1 < cap) { memcpy(out_json + pos, p1, l1); pos += l1; }
    pos = mulk_web_append_json_escaped(out_json, cap, pos, method ? method : "GET");
    if (pos + 1u < cap) { out_json[pos++] = ' '; }
    pos = mulk_web_append_json_escaped(out_json, cap, pos, path ? path : "/");
    const char* p2 = "\",\"result\":\"";
    size_t l2 = strlen(p2);
    if (pos + l2 < cap) { memcpy(out_json + pos, p2, l2); pos += l2; }
    pos = mulk_web_append_json_escaped(out_json, cap, pos, cap_ptr ? cap_ptr : "");
    const char* p3 = "\",\"ok\":true}";
    size_t l3 = strlen(p3);
    if (pos + l3 < cap) { memcpy(out_json + pos, p3, l3); pos += l3; }
    out_json[pos < cap ? pos : cap - 1u] = '\0';
    return pos;
}

MULK_WEB_UNUSED static _Thread_local char* mulk_web_wrap_dyn = NULL;
MULK_WEB_UNUSED static _Thread_local size_t mulk_web_wrap_cap = 0u;

static inline const char* mulk_web_resolve_captured_body(
    MulkWebRoute* rt, const char* method, const char* path, char* body_buf, size_t body_cap, size_t* out_len
) {
    const char* cap_ptr = mulk_route_capture_ptr();
    size_t cap_len = mulk_route_capture_len();
    if (!cap_ptr[0]) {
        size_t bl = strlen(body_buf);
        if (out_len) *out_len = bl;
        return body_buf;
    }
    if (cap_ptr[0] == '{' || cap_ptr[0] == '[' || cap_ptr[0] == '<' || mulk_web_resp_ctype[0]) {
        if (cap_len >= body_cap) {
            if (out_len) *out_len = cap_len;
            return cap_ptr;
        }
        if (out_len) *out_len = cap_len;
        return body_buf;
    }
    size_t need = mulk_web_wrapped_json_needed(method ? method : rt->method, path ? path : rt->pattern, cap_ptr);
    if (need <= body_cap) {
        size_t wl = mulk_web_format_wrapped_result(method ? method : rt->method, path ? path : rt->pattern, cap_ptr, body_buf, body_cap);
        if (out_len) *out_len = wl;
        return body_buf;
    }
#ifndef MULK_NO_HEAP
    if (need <= ((size_t)16u << 20)) {
        if (need > mulk_web_wrap_cap) {
            size_t ncap = mulk_web_wrap_cap ? mulk_web_wrap_cap : 65536u;
            while (ncap < need && ncap < ((size_t)16u << 20)) ncap *= 2u;
            if (ncap < need) ncap = need;
            char* nb = (char*)realloc(mulk_web_wrap_dyn, ncap);
            if (nb) {
                mulk_web_wrap_dyn = nb;
                mulk_web_wrap_cap = ncap;
            }
        }
        if (mulk_web_wrap_dyn && mulk_web_wrap_cap >= need) {
            size_t wl = mulk_web_format_wrapped_result(method ? method : rt->method, path ? path : rt->pattern, cap_ptr, mulk_web_wrap_dyn, mulk_web_wrap_cap);
            if (out_len) *out_len = wl;
            return mulk_web_wrap_dyn;
        }
    }
#endif
    size_t wl = mulk_web_format_wrapped_result(method ? method : rt->method, path ? path : rt->pattern, cap_ptr, body_buf, body_cap);
    if (out_len) *out_len = wl;
    return body_buf;
}

static inline void mulk_web_exec_route_capture(
    MulkWebRoute* rt, const char* method, const char* path, char* out_json, size_t cap
) {
    if (!rt) {
        static const char NF[] = "{\"error\":\"not_found\"}";
        size_t nl = sizeof(NF) - 1u;
        if (cap > 1u) {
            if (nl >= cap) nl = cap - 1u;
            memcpy(out_json, NF, nl);
            out_json[nl] = '\0';
        }
        return;
    }
    mulk_route_capture_reset();
    mulk_web_req_status = 0;
    mulk_web_resp_ctype[0] = '\0';
    mulk_web_resp_custom_headers[0] = '\0';
    mulk_web_stream_active = 0;
    mulk_web_req_used = 0;
    if (rt->handler) {
        mulk_route_capture_on = 1;
        rt->handler();
        mulk_route_capture_on = 0;
    }
    const char* cap_ptr = mulk_route_capture_ptr();
    size_t cap_len = mulk_route_capture_len();
    if (cap_ptr[0]) {
        if (cap_ptr[0] == '{' || cap_ptr[0] == '[' || cap_ptr[0] == '<' || mulk_web_resp_ctype[0]) {
            size_t cpy = cap_len;
            if (cap > 1u) {
                if (cpy >= cap) cpy = cap - 1u;
                memcpy(out_json, cap_ptr, cpy);
                out_json[cpy] = '\0';
            }
            return;
        }
        (void)mulk_web_format_wrapped_result(method ? method : rt->method, path ? path : rt->pattern, cap_ptr, out_json, cap);
        return;
    }
    const char* fb = rt->body[0] ? rt->body : "{\"ok\":true}";
    size_t flen = strlen(fb);
    if (cap > 1u) {
        if (flen >= cap) flen = cap - 1u;
        memcpy(out_json, fb, flen);
        out_json[flen] = '\0';
    }
}

static inline void mulk_web_hpack_try_decode_huffman(const uint8_t* src, size_t slen, char* out, size_t cap) {
    typedef struct { uint16_t code; uint8_t bits; char ch; } HCode;
    static const HCode TBL[] = {
        {0x00, 5, '0'}, {0x01, 5, '1'}, {0x02, 5, '2'}, {0x03, 5, 'a'},
        {0x04, 5, 'c'}, {0x05, 5, 'e'}, {0x06, 5, 'i'}, {0x07, 5, 'o'},
        {0x08, 5, 's'}, {0x09, 5, 't'}, {0x14, 6, ' '}, {0x15, 6, '%'},
        {0x16, 6, '-'}, {0x17, 6, '.'}, {0x18, 6, '/'}, {0x19, 6, '3'},
        {0x1a, 6, '4'}, {0x1b, 6, '5'}, {0x1c, 6, '6'}, {0x1d, 6, '7'},
        {0x1e, 6, '8'}, {0x1f, 6, '9'}, {0x20, 6, '='}, {0x21, 6, 'A'},
        {0x22, 6, '_'}, {0x23, 6, 'b'}, {0x24, 6, 'd'}, {0x25, 6, 'f'},
        {0x26, 6, 'g'}, {0x27, 6, 'h'}, {0x28, 6, 'l'}, {0x29, 6, 'm'},
        {0x2a, 6, 'n'}, {0x2b, 6, 'p'}, {0x2c, 6, 'r'}, {0x2d, 6, 'u'},
        {0x74, 7, 'j'}, {0x75, 7, 'k'}, {0x76, 7, 'q'}, {0x77, 7, 'v'},
        {0x78, 7, 'w'}, {0x79, 7, 'x'}, {0x7a, 7, 'y'}, {0x7b, 7, 'z'}
    };
    uint64_t acc = 0;
    int nbits = 0;
    size_t w = 0;
    for (size_t i = 0; i < slen && w + 1u < cap; ++i) {
        acc = (acc << 8) | src[i];
        nbits += 8;
        while (nbits >= 5 && w + 1u < cap) {
            int matched = 0;
            for (size_t k = 0; k < sizeof(TBL) / sizeof(TBL[0]); ++k) {
                uint8_t b = TBL[k].bits;
                if (nbits >= (int)b) {
                    uint16_t top = (uint16_t)((acc >> (nbits - b)) & ((1u << b) - 1u));
                    if (top == TBL[k].code) {
                        out[w++] = TBL[k].ch;
                        nbits -= (int)b;
                        matched = 1;
                        break;
                    }
                }
            }
            if (!matched) {
                if (nbits <= 7 && (acc & ((1u << nbits) - 1u)) == ((1u << nbits) - 1u)) {
                    nbits = 0;
                    break;
                }
                acc &= (1ULL << (nbits - 1)) - 1ULL;
                nbits--;
            }
        }
    }
    out[w] = '\0';
}

static inline int mulk_web_hex_val(char c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return 10 + (c - 'a');
    if (c >= 'A' && c <= 'F') return 10 + (c - 'A');
    return -1;
}

MULK_WEB_UNUSED static inline const char* mulk_web_req_path(void) {
    return mulk_req_path_buf;
}

MULK_WEB_UNUSED static inline const char* mulk_web_req_body(void) {
    return (mulk_req_body_use_dyn && mulk_req_body_dyn) ? mulk_req_body_dyn : mulk_req_body_buf;
}

MULK_WEB_UNUSED static inline const char* mulk_web_req_header(const char* name) {
    char* out = mulk_ws_next_slot();
    if (!name || !name[0] || !mulk_req_headers_buf[0]) return out;
    (void)mulk_ws_extract_header(mulk_req_headers_buf, name, out, 512u);
    return out;
}

MULK_WEB_UNUSED static inline void mulk_web_set_resp_status(int64_t code) {
    if (code >= 100 && code <= 599) {
        mulk_web_req_status = (int)code;
    }
}

MULK_WEB_UNUSED static inline int64_t mulk_web_set_resp_header(const char* name, const char* value) {
    if (!name || !name[0] || !value) return -1;
    size_t nlen = strlen(name);
    for (size_t i = 0; i < nlen; ++i) {
        unsigned char c = (unsigned char)name[i];
        if (c == '\r' || c == '\n' || c == ':' || c <= 0x20u || c >= 0x7fu) return -1;
    }
    size_t vlen = strlen(value);
    for (size_t i = 0; i < vlen; ++i) {
        unsigned char c = (unsigned char)value[i];
        if (c == '\r' || c == '\n' || c == '\0') return -1;
    }
    if ((nlen == 14u && mulk_web_strncasecmp(name, "Content-Length", 14) == 0) ||
        (nlen == 17u && mulk_web_strncasecmp(name, "Transfer-Encoding", 17) == 0) ||
        (nlen == 10u && mulk_web_strncasecmp(name, "Connection", 10) == 0)) {
        return -1;
    }
    if (nlen == 12u && mulk_web_strncasecmp(name, "Content-Type", 12) == 0) {
        if (vlen >= sizeof(mulk_web_resp_ctype)) return -1;
        memcpy(mulk_web_resp_ctype, value, vlen + 1u);
        return 0;
    }
    size_t cur = strlen(mulk_web_resp_custom_headers);
    size_t add = nlen + 2u + vlen + 2u;
    if (cur + add + 1u >= sizeof(mulk_web_resp_custom_headers)) return -1;
    memcpy(mulk_web_resp_custom_headers + cur, name, nlen);
    cur += nlen;
    mulk_web_resp_custom_headers[cur++] = ':';
    mulk_web_resp_custom_headers[cur++] = ' ';
    memcpy(mulk_web_resp_custom_headers + cur, value, vlen);
    cur += vlen;
    mulk_web_resp_custom_headers[cur++] = '\r';
    mulk_web_resp_custom_headers[cur++] = '\n';
    mulk_web_resp_custom_headers[cur] = '\0';
    return 0;
}

MULK_WEB_UNUSED static inline int mulk_web_ascii_eq_ci(const char* a, const char* b) {
    if (!a || !b) return 0;
    while (*a && *b) {
        char ca = (*a >= 'A' && *a <= 'Z') ? (char)(*a + 32) : *a;
        char cb = (*b >= 'A' && *b <= 'Z') ? (char)(*b + 32) : *b;
        if (ca != cb) return 0;
        ++a; ++b;
    }
    return (*a == '\0' && *b == '\0') ? 1 : 0;
}

MULK_WEB_UNUSED static inline int mulk_web_ends_with_ci(const char* s, const char* suffix) {
    if (!s || !suffix) return 0;
    size_t sl = strlen(s), xl = strlen(suffix);
    if (sl < xl) return 0;
    return mulk_web_ascii_eq_ci(s + (sl - xl), suffix);
}

MULK_WEB_UNUSED static inline bool mulk_web_is_unsafe_ipv4_host_order(uint32_t ip) {
    uint8_t b0 = (uint8_t)((ip >> 24) & 0xFFu);
    uint8_t b1 = (uint8_t)((ip >> 16) & 0xFFu);
    uint8_t b2 = (uint8_t)((ip >> 8) & 0xFFu);
    if (b0 == 0u) return true;                                  /* 0.0.0.0/8 */
    if (b0 == 10u) return true;                                 /* 10.0.0.0/8 */
    if (b0 == 100u && (b1 >= 64u && b1 <= 127u)) return true;   /* 100.64.0.0/10 CGNAT */
    if (b0 == 127u) return true;                                /* 127.0.0.0/8 loopback */
    if (b0 == 169u && b1 == 254u) return true;                  /* 169.254.0.0/16 IMDS/link-local */
    if (b0 == 172u && (b1 >= 16u && b1 <= 31u)) return true;    /* 172.16.0.0/12 */
    if (b0 == 192u && b1 == 0u && b2 == 0u) return true;        /* 192.0.0.0/24 */
    if (b0 == 192u && b1 == 168u) return true;                  /* 192.168.0.0/16 */
    if (b0 == 198u && (b1 == 18u || b1 == 19u)) return true;    /* 198.18.0.0/15 */
    if (b0 >= 224u) return true;                                /* multicast / reserved / broadcast */
    return false;
}

MULK_WEB_UNUSED static inline bool mulk_web_parse_general_ipv4(const char* s, uint32_t* out_ip) {
    if (!s || !s[0]) return false;
    unsigned long parts[4] = {0, 0, 0, 0};
    int count = 0;
    const char* p = s;
    while (*p) {
        if (count >= 4) return false;
        if (*p < '0' || *p > '9') return false;
        char* endp = NULL;
        errno = 0;
        unsigned long v = strtoul(p, &endp, 0); /* base 0: dec, 0-octal, 0x-hex */
        if (errno != 0 || endp == p) return false;
        parts[count++] = v;
        p = endp;
        if (*p == '.') {
            ++p;
            if (!*p) return false;
        } else if (*p != '\0') {
            return false;
        }
    }
    uint32_t ip = 0;
    if (count == 1) {
        if (parts[0] > 0xFFFFFFFFul) return false;
        ip = (uint32_t)parts[0];
    } else if (count == 2) {
        if (parts[0] > 0xFFul || parts[1] > 0xFFFFFFul) return false;
        ip = ((uint32_t)parts[0] << 24) | (uint32_t)parts[1];
    } else if (count == 3) {
        if (parts[0] > 0xFFul || parts[1] > 0xFFul || parts[2] > 0xFFFFul) return false;
        ip = ((uint32_t)parts[0] << 24) | ((uint32_t)parts[1] << 16) | (uint32_t)parts[2];
    } else if (count == 4) {
        for (int i = 0; i < 4; ++i) {
            if (parts[i] > 0xFFul) return false;
        }
        ip = ((uint32_t)parts[0] << 24) | ((uint32_t)parts[1] << 16) |
             ((uint32_t)parts[2] << 8) | (uint32_t)parts[3];
    } else {
        return false;
    }
    *out_ip = ip;
    return true;
}

MULK_WEB_UNUSED static inline bool mulk_web_is_unsafe_ipv6(const struct in6_addr* a6) {
    const uint8_t* b = a6->s6_addr;
    bool all_zero = true;
    for (int i = 0; i < 15; ++i) {
        if (b[i] != 0u) { all_zero = false; break; }
    }
    if (all_zero && (b[15] == 0u || b[15] == 1u)) return true; /* :: and ::1 */
    if ((b[0] & 0xFEu) == 0xFCu) return true;                  /* fc00::/7 ULA (includes fd00:ec2::254) */
    if (b[0] == 0xFEu && (b[1] & 0xC0u) == 0x80u) return true; /* fe80::/10 link-local */
    if (b[0] == 0xFFu) return true;                            /* ff00::/8 multicast */
    /* IPv4-mapped ::ffff:a.b.c.d */
    bool v4_mapped = true;
    for (int i = 0; i < 10; ++i) {
        if (b[i] != 0u) { v4_mapped = false; break; }
    }
    if (v4_mapped && ((b[10] == 0xFFu && b[11] == 0xFFu) || (b[10] == 0x00u && b[11] == 0x00u))) {
        uint32_t v4 = ((uint32_t)b[12] << 24) | ((uint32_t)b[13] << 16) |
                      ((uint32_t)b[14] << 8) | (uint32_t)b[15];
        return mulk_web_is_unsafe_ipv4_host_order(v4);
    }
    return false;
}

static inline uint64_t mulk_web_ssrf_mono_ms(void) {
#if defined(_WIN32)
    return (uint64_t)GetTickCount64();
#else
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000ULL + (uint64_t)(ts.tv_nsec / 1000000L);
#endif
}

typedef struct MulkSsrfDnsCacheEntry {
    char host[128];
    uint64_t exp_ms;
    bool unsafe;
    bool valid;
} MulkSsrfDnsCacheEntry;

MULK_WEB_UNUSED static _Thread_local MulkSsrfDnsCacheEntry mulk_ssrf_dns_cache[16];
MULK_WEB_UNUSED static _Thread_local size_t mulk_ssrf_dns_cache_next = 0u;

MULK_WEB_UNUSED static inline bool mulk_web_is_unsafe_ssrf_url(const char* raw_url) {
    if (!raw_url || !raw_url[0]) return false;
    while (*raw_url == ' ' || *raw_url == '\t') ++raw_url;
    if (!*raw_url) return false;
    const char* sep = strstr(raw_url, "://");
    if (!sep || sep == raw_url) return true;
    size_t slen = (size_t)(sep - raw_url);
    char scheme[16];
    if (slen >= sizeof(scheme)) return true;
    for (size_t i = 0; i < slen; ++i) {
        char c = raw_url[i];
        scheme[i] = (c >= 'A' && c <= 'Z') ? (char)(c + 32) : c;
    }
    scheme[slen] = '\0';
    if (strcmp(scheme, "http") != 0 && strcmp(scheme, "https") != 0) return true;

    const char* auth_start = sep + 3;
    const char* auth_end = auth_start;
    while (*auth_end && *auth_end != '/' && *auth_end != '?' && *auth_end != '#') {
        if ((unsigned char)*auth_end < 0x20u) return true;
        ++auth_end;
    }
    const char* at = (const char*)memchr(auth_start, '@', (size_t)(auth_end - auth_start));
    const char* host_start = at ? (at + 1) : auth_start;
    size_t hraw_len = (size_t)(auth_end - host_start);
    if (hraw_len == 0u || hraw_len >= 512u) return true;

    char host[512];
    if (host_start[0] == '[') {
        const char* rb = (const char*)memchr(host_start + 1, ']', hraw_len - 1u);
        if (!rb) return true;
        size_t inner = (size_t)(rb - (host_start + 1));
        if (inner == 0u || inner >= sizeof(host)) return true;
        memcpy(host, host_start + 1, inner);
        host[inner] = '\0';
        char* pct = strchr(host, '%');
        if (pct) *pct = '\0';
    } else {
        char tmp_auth[512];
        memcpy(tmp_auth, host_start, hraw_len);
        tmp_auth[hraw_len] = '\0';
        char* colon = strchr(tmp_auth, ':');
        if (colon) *colon = '\0';
        /* Percent-decode host bytes safely */
        size_t w = 0u;
        for (size_t i = 0; tmp_auth[i] && w + 1u < sizeof(host); ++i) {
            if (tmp_auth[i] == '%' && tmp_auth[i + 1] && tmp_auth[i + 2]) {
                int h1 = mulk_web_hex_val(tmp_auth[i + 1]);
                int h2 = mulk_web_hex_val(tmp_auth[i + 2]);
                if (h1 >= 0 && h2 >= 0) {
                    char dc = (char)((h1 << 4) | h2);
                    if ((unsigned char)dc < 0x20u) return true;
                    host[w++] = dc;
                    i += 2u;
                    continue;
                }
            }
            host[w++] = tmp_auth[i];
        }
        host[w] = '\0';
    }
    size_t hlen = strlen(host);
    while (hlen > 0u && host[hlen - 1u] == '.') host[--hlen] = '\0';
    if (hlen == 0u) return true;

    if (mulk_web_ascii_eq_ci(host, "localhost") ||
        mulk_web_ends_with_ci(host, ".localhost") ||
        mulk_web_ends_with_ci(host, ".local") ||
        mulk_web_ends_with_ci(host, ".internal") ||
        mulk_web_ascii_eq_ci(host, "metadata.google.internal") ||
        mulk_web_ascii_eq_ci(host, "metadata.goog")) {
        return true;
    }

    uint32_t v4 = 0u;
    if (mulk_web_parse_general_ipv4(host, &v4)) {
        return mulk_web_is_unsafe_ipv4_host_order(v4);
    }

    struct in6_addr a6;
    if (inet_pton(AF_INET6, host, &a6) == 1) {
        return mulk_web_is_unsafe_ipv6(&a6);
    }

    /* Short-TTL per-thread DNS verdict cache prevents repeated synchronous lookups from stalling workers */
    char host_lc[128];
    bool cacheable = (hlen < sizeof(host_lc));
    if (cacheable) {
        for (size_t i = 0u; i < hlen; ++i) {
            char c = host[i];
            host_lc[i] = (c >= 'A' && c <= 'Z') ? (char)(c + 32) : c;
        }
        host_lc[hlen] = '\0';
        uint64_t now_ms = mulk_web_ssrf_mono_ms();
        for (size_t i = 0u; i < 16u; ++i) {
            if (mulk_ssrf_dns_cache[i].valid &&
                now_ms < mulk_ssrf_dns_cache[i].exp_ms &&
                strcmp(mulk_ssrf_dns_cache[i].host, host_lc) == 0) {
                return mulk_ssrf_dns_cache[i].unsafe;
            }
        }
    }

    /* Resolve hostname and fail closed if any resolved address is private, loopback, or link-local */
    bool unsafe = false;
    struct addrinfo hints;
    memset(&hints, 0, sizeof(hints));
    hints.ai_family = AF_UNSPEC;
    hints.ai_socktype = SOCK_STREAM;
    struct addrinfo* res = NULL;
    if (getaddrinfo(host, NULL, &hints, &res) == 0 && res != NULL) {
        for (const struct addrinfo* it = res; it != NULL; it = it->ai_next) {
            if (it->ai_family == AF_INET && it->ai_addrlen >= (socklen_t)sizeof(struct sockaddr_in)) {
                const struct sockaddr_in* sin = (const struct sockaddr_in*)it->ai_addr;
                uint32_t ip = ntohl(sin->sin_addr.s_addr);
                if (mulk_web_is_unsafe_ipv4_host_order(ip)) { unsafe = true; break; }
            } else if (it->ai_family == AF_INET6 && it->ai_addrlen >= (socklen_t)sizeof(struct sockaddr_in6)) {
                const struct sockaddr_in6* sin6 = (const struct sockaddr_in6*)it->ai_addr;
                if (mulk_web_is_unsafe_ipv6(&sin6->sin6_addr)) { unsafe = true; break; }
            }
        }
        freeaddrinfo(res);
    }
    if (cacheable) {
        size_t slot = mulk_ssrf_dns_cache_next;
        for (size_t i = 0u; i < 16u; ++i) {
            if (mulk_ssrf_dns_cache[i].valid && strcmp(mulk_ssrf_dns_cache[i].host, host_lc) == 0) {
                slot = i;
                break;
            }
        }
        if (slot == mulk_ssrf_dns_cache_next) {
            mulk_ssrf_dns_cache_next = (mulk_ssrf_dns_cache_next + 1u) % 16u;
        }
        memcpy(mulk_ssrf_dns_cache[slot].host, host_lc, hlen + 1u);
        mulk_ssrf_dns_cache[slot].unsafe = unsafe;
        mulk_ssrf_dns_cache[slot].exp_ms = mulk_web_ssrf_mono_ms() + 10000ULL;
        mulk_ssrf_dns_cache[slot].valid = true;
    }
    return unsafe;
}

MULK_WEB_UNUSED static inline bool mulk_web_contains_normalized_ci(
    const char* haystack,
    const char* needle
) {
    if (!haystack || !needle || !needle[0]) return false;
    char norm[8192];
    size_t w = 0u;
    bool prev_ws = false;
    for (size_t i = 0u; haystack[i] && w + 1u < sizeof(norm); ++i) {
        char c = haystack[i];
        if (c == '/' && haystack[i + 1u] == '*') {
            size_t j = i + 2u;
            while (haystack[j] && !(haystack[j] == '*' && haystack[j + 1u] == '/')) ++j;
            if (haystack[j]) {
                i = j + 1u;
                if (!prev_ws && w > 0u) { norm[w++] = ' '; prev_ws = true; }
                continue;
            }
        }
        if (c == '%' && haystack[i + 1u] && haystack[i + 2u]) {
            int h1 = mulk_web_hex_val(haystack[i + 1u]);
            int h2 = mulk_web_hex_val(haystack[i + 2u]);
            if (h1 >= 0 && h2 >= 0) {
                char dc = (char)((h1 << 4) | h2);
                if (dc == '%' && haystack[i + 3u] == '2' && haystack[i + 4u] == 'e') {
                    /* preserve double-encoded detection */
                } else {
                    c = dc;
                    i += 2u;
                }
            }
        }
        if (c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\v' || c == '\f') {
            if (!prev_ws) {
                norm[w++] = ' ';
                prev_ws = true;
            }
            continue;
        }
        prev_ws = false;
        norm[w++] = (c >= 'A' && c <= 'Z') ? (char)(c + 32) : c;
    }
    norm[w] = '\0';

    size_t nl = strlen(needle);
    if (nl > w) return false;
    for (size_t i = 0u; i + nl <= w; ++i) {
        bool match = true;
        for (size_t j = 0u; j < nl; ++j) {
            char nc = (needle[j] >= 'A' && needle[j] <= 'Z') ? (char)(needle[j] + 32) : needle[j];
            if (norm[i + j] != nc) { match = false; break; }
        }
        if (match) return true;
    }
    return false;
}

MULK_WEB_UNUSED static inline const char* mulk_web_req_query_param(const char* key) {
    char* out = mulk_ws_next_slot();
    if (!key || !key[0] || !mulk_req_query_buf[0]) return out;
    size_t klen = strlen(key);
    const char* p = mulk_req_query_buf;
    while (*p) {
        const char* amp = strchr(p, '&');
        size_t plen = amp ? (size_t)(amp - p) : strlen(p);
        const char* eq = (const char*)memchr(p, '=', plen);
        if (eq && (size_t)(eq - p) == klen && strncmp(p, key, klen) == 0) {
            const char* vp = eq + 1;
            size_t vlen = plen - (size_t)(vp - p);
            size_t w = 0u;
            for (size_t i = 0; i < vlen && w + 1u < 4096u; ++i) {
                if (vp[i] == '+') {
                    out[w++] = ' ';
                } else if (vp[i] == '%' && i + 2u < vlen) {
                    int h1 = mulk_web_hex_val(vp[i + 1u]);
                    int h2 = mulk_web_hex_val(vp[i + 2u]);
                    if (h1 >= 0 && h2 >= 0) {
                        out[w++] = (char)((h1 << 4) | h2);
                        i += 2u;
                        continue;
                    }
                    out[w++] = vp[i];
                } else {
                    out[w++] = vp[i];
                }
            }
            out[w] = '\0';
            return out;
        }
        if (!amp) break;
        p = amp + 1;
    }
    return out;
}

static inline MulkWebRoute* mulk_web_match_h2_headers(
    const uint8_t* hdr_payload, size_t plen, const char** out_method
) {
    char raw_ascii[1024];
    char huff_ascii[1024];
    size_t rw = 0;
    for (size_t i = 0; i < plen && rw + 1u < sizeof(raw_ascii); ++i) {
        uint8_t b = hdr_payload[i];
        if (b >= 32u && b < 127u) raw_ascii[rw++] = (char)b;
    }
    raw_ascii[rw] = '\0';
    mulk_web_hpack_try_decode_huffman(hdr_payload, plen, huff_ascii, sizeof(huff_ascii));

    MulkWebRoute* best = NULL;
    size_t best_len = 0;
    for (int i = 0; i < mulk_web_route_cap; ++i) {
        if (!mulk_web_routes[i].in_use) continue;
        const char* pat = mulk_web_routes[i].pattern;
        size_t pat_len = strlen(pat);
        if (pat_len <= 1u) continue;
        if (strstr(raw_ascii, pat) != NULL || strstr(huff_ascii, pat) != NULL) {
            if (pat_len > best_len) {
                best = &mulk_web_routes[i];
                best_len = pat_len;
                if (out_method) *out_method = mulk_web_routes[i].method;
            }
        }
    }
    return best;
}

MULK_WEB_UNUSED static atomic_int mulk_web_stop_requested = 0;

static void mulk_web_on_signal(int sig) {
    (void)sig;
    atomic_store_explicit(&mulk_web_stop_requested, 1, memory_order_release);
}

static inline int64_t mulk_web_now_ms(void) {
#if defined(_WIN32)
    return (int64_t)GetTickCount64();
#else
    struct timespec ts;
    clock_gettime(CLOCK_REALTIME, &ts);
    return (int64_t)ts.tv_sec * 1000LL + (int64_t)(ts.tv_nsec / 1000000L);
#endif
}

static inline int64_t mulk_web_mono_us(void) {
#if defined(_WIN32)
    return (int64_t)GetTickCount64() * 1000LL;
#else
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (int64_t)ts.tv_sec * 1000000LL + (int64_t)(ts.tv_nsec / 1000L);
#endif
}

static inline void mulk_web_set_sock_timeouts(int fd, int timeout_ms) {
    if (fd < 0) return;
    int yes = 1;
    (void)mulk_compat_sock_setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &yes, sizeof(yes));
    if (timeout_ms <= 0) return;
    mulk_compat_sock_set_timeouts_ms(fd, timeout_ms, timeout_ms);
}

static inline int mulk_web_wants_keepalive(const char* req, const char* wire_ver) {
    char conn_hdr[128] = {0};
    if (mulk_ws_extract_header(req, "Connection", conn_hdr, sizeof(conn_hdr))) {
        if (mulk_ws_find_ci(conn_hdr, "close") != NULL) return 0;
        if (mulk_ws_find_ci(conn_hdr, "keep-alive") != NULL) return 1;
    }
    if (wire_ver && strcmp(wire_ver, "HTTP/1.0") == 0) return 0;
    return 1;
}

/* RFC 9112 Transfer-Encoding: chunked decoder.
 * Returns:
 *   1 if complete (sets *out_consumed to wire bytes consumed, optionally stores body via mulk_req_body_set),
 *   0 if incomplete (need more bytes),
 *  -1 if malformed chunk framing.
 */
static inline int mulk_web_decode_chunked(
    const char* src, size_t len, size_t* out_consumed, int store_body
) {
    if (out_consumed) *out_consumed = 0u;
    if (store_body) mulk_req_body_reset();
    size_t pos = 0u;
    size_t total_decoded = 0u;
    for (;;) {
        if (pos >= len) return 0;
        const char* nl = (const char*)memchr(src + pos, '\n', len - pos);
        if (!nl) return 0;
        size_t nl_idx = (size_t)(nl - src);
        size_t line_end = (nl_idx > pos && src[nl_idx - 1u] == '\r') ? (nl_idx - 1u) : nl_idx;
        if (nl_idx == pos) return -1;
        size_t hex_end = pos;
        while (hex_end < line_end && src[hex_end] != ';' && src[hex_end] != ' ' && src[hex_end] != '\t') {
            hex_end++;
        }
        if (hex_end == pos) return -1;
        size_t chunk_sz = 0u;
        for (size_t i = pos; i < hex_end; ++i) {
            char hc = src[i];
            int hv = (hc >= '0' && hc <= '9') ? (hc - '0')
                   : (hc >= 'a' && hc <= 'f') ? (10 + (hc - 'a'))
                   : (hc >= 'A' && hc <= 'F') ? (10 + (hc - 'A')) : -1;
            if (hv < 0) return -1;
            if (chunk_sz > (((size_t)16u << 20) >> 4)) return -1;
            chunk_sz = (chunk_sz << 4) | (size_t)hv;
        }
        if (chunk_sz > ((size_t)16u << 20) || total_decoded + chunk_sz > ((size_t)16u << 20)) return -1;
        pos = nl_idx + 1u;
        if (chunk_sz == 0u) {
            for (;;) {
                if (pos >= len) return 0;
                const char* tnl = (const char*)memchr(src + pos, '\n', len - pos);
                if (!tnl) return 0;
                size_t line_start = pos;
                size_t tnl_idx = (size_t)(tnl - src);
                size_t t_end = (tnl_idx > line_start && src[tnl_idx - 1u] == '\r') ? (tnl_idx - 1u) : tnl_idx;
                pos = tnl_idx + 1u;
                if (t_end == line_start) break;
            }
            if (out_consumed) *out_consumed = pos;
            return 1;
        }
        if (pos + chunk_sz >= len) return 0;
        if (store_body) mulk_req_body_append_bytes(src + pos, chunk_sz);
        total_decoded += chunk_sz;
        pos += chunk_sz;
        if (src[pos] == '\r') {
            if (pos + 1u >= len) return 0;
            if (src[pos + 1u] != '\n') return -1;
            pos += 2u;
        } else if (src[pos] == '\n') {
            pos += 1u;
        } else {
            return -1;
        }
    }
}

static inline ssize_t mulk_web_read_http_message(
    MulkWebConn* conn, char* buf, size_t cap, int timeout_ms, size_t* io_carry
) {
    size_t total = (io_carry && *io_carry < cap) ? *io_carry : 0;
    if (io_carry) *io_carry = 0;
    size_t expected_total = 0;
    size_t hdr_bytes_found = 0;
    int headers_done = 0;
    int is_chunked = 0;
    if (!conn || !buf || cap < 2u) return -1;
    buf[total] = '\0';

    for (;;) {
        if (total >= 24u && memcmp(buf, "PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n", 24) == 0) {
            if (mulk_web_conn_wait_read(conn, 15) > 0 && total + 1u < cap) {
                ssize_t more = mulk_web_conn_recv(conn, buf + total, cap - 1u - total);
                if (more > 0) total += (size_t)more;
                buf[total] = '\0';
            }
            return (ssize_t)total;
        }

        if (!headers_done && total > 0u) {
            const char* hdr_end = strstr(buf, "\r\n\r\n");
            if (hdr_end) {
                headers_done = 1;
                hdr_bytes_found = (size_t)(hdr_end - buf) + 4u;
                char cl_buf[32] = {0};
                char te_buf[64] = {0};
                size_t content_len = 0;
                if (mulk_ws_extract_header(buf, "Transfer-Encoding", te_buf, sizeof(te_buf)) &&
                    mulk_ws_find_ci(te_buf, "chunked") != NULL) {
                    is_chunked = 1;
                }
                if (mulk_ws_extract_header(buf, "Content-Length", cl_buf, sizeof(cl_buf))) {
                    long long v = strtoll(cl_buf, NULL, 10);
                    if (v > 0) content_len = (size_t)v;
                }
                expected_total = hdr_bytes_found + content_len;
                if (expected_total + 1u > cap) expected_total = cap - 1u;
            }
        }
        if (headers_done) {
            if (is_chunked) {
                size_t consumed = 0u;
                int cr = mulk_web_decode_chunked(buf + hdr_bytes_found, total - hdr_bytes_found, &consumed, 0);
                if (cr == 1) {
                    expected_total = hdr_bytes_found + consumed;
                    if (io_carry) *io_carry = total - expected_total;
                    return (ssize_t)expected_total;
                }
                if (cr < 0) {
                    return (ssize_t)total;
                }
            } else if (total >= expected_total) {
                if (io_carry) *io_carry = total - expected_total;
                return (ssize_t)expected_total;
            }
        }
        if (total + 1u >= cap) break;
        if (mulk_web_conn_wait_read(conn, timeout_ms) <= 0) {
            return (total > 0) ? (ssize_t)total : -1;
        }
        ssize_t n = mulk_web_conn_recv(conn, buf + total, cap - 1u - total);
        if (n <= 0) {
            return (total > 0) ? (ssize_t)total : n;
        }
        total += (size_t)n;
        buf[total] = '\0';
    }
    return (ssize_t)total;
}

MULK_WEB_UNUSED static atomic_int mulk_web_log_json_cached = -1;

static inline void mulk_web_refresh_log_flag(void) {
    const char* fmt = getenv("MULK_HTTP_LOG");
    int on = (fmt && strcmp(fmt, "json") == 0) ? 1 : 0;
    atomic_store_explicit(&mulk_web_log_json_cached, on, memory_order_release);
}

static inline void mulk_web_log_access_json(
    const char* method, const char* path, int status, int64_t duration_us, int keep_alive, int tls_on
) {
    int on = atomic_load_explicit(&mulk_web_log_json_cached, memory_order_relaxed);
    if (on < 0) {
        const char* fmt = getenv("MULK_HTTP_LOG");
        on = (fmt && strcmp(fmt, "json") == 0) ? 1 : 0;
        atomic_store_explicit(&mulk_web_log_json_cached, on, memory_order_relaxed);
    }
    if (!on) return;
    char em[64], ep[512];
    mulk_web_json_escape(method ? method : "GET", em, sizeof(em));
    mulk_web_json_escape(path ? path : "/", ep, sizeof(ep));
    fprintf(
        stderr,
        "{\"ts_ms\":%lld,\"level\":\"info\",\"method\":\"%s\",\"path\":\"%s\",\"status\":%d,\"duration_us\":%lld,\"keep_alive\":%s,\"tls\":%s}\n",
        (long long)mulk_web_now_ms(), em, ep, status, (long long)duration_us,
        keep_alive ? "true" : "false", tls_on ? "true" : "false"
    );
    fflush(stderr);
}

static inline void mulk_web_parse_req_line(
    const char* req, char* method, size_t mcap, char* path, size_t pcap, char* ver, size_t vcap
) {
    const char* sp1 = strchr(req, ' ');
    if (!sp1) {
        snprintf(method, mcap, "GET");
        snprintf(path, pcap, "/");
        snprintf(ver, vcap, "HTTP/1.1");
        return;
    }
    size_t ml = (size_t)(sp1 - req);
    if (ml >= mcap) ml = mcap - 1u;
    memcpy(method, req, ml);
    method[ml] = '\0';

    const char* p = sp1 + 1;
    while (*p == ' ') p++;
    const char* sp2 = p;
    while (*sp2 && *sp2 != ' ' && *sp2 != '\r' && *sp2 != '\n') sp2++;
    size_t pl = (size_t)(sp2 - p);
    if (pl >= pcap) pl = pcap - 1u;
    memcpy(path, p, pl);
    path[pl] = '\0';

    while (*sp2 == ' ') sp2++;
    const char* eol = sp2;
    while (*eol && *eol != '\r' && *eol != '\n' && *eol != ' ') eol++;
    size_t vl = (size_t)(eol - sp2);
    if (vl == 0u) {
        snprintf(ver, vcap, "HTTP/1.1");
    } else {
        if (vl >= vcap) vl = vcap - 1u;
        memcpy(ver, sp2, vl);
        ver[vl] = '\0';
    }
}

static inline void mulk_web_handle_client(
    MulkWebConn* conn, const char* rx_backend, int workers, int route_count, int timeout_ms,
    char* req, size_t req_cap, char* body_buf, size_t body_cap, char* resp, size_t resp_cap
) {
    int ka_timeout_s = (timeout_ms + 999) / 1000;
    if (ka_timeout_s < 1) ka_timeout_s = 1;
    const int ka_max = 10000;
    const int is_tls = (conn && conn->tls != NULL) ? 1 : 0;

    size_t carry = 0;
    for (int req_idx = 0; req_idx < ka_max; ++req_idx) {
        if (atomic_load_explicit(&mulk_web_stop_requested, memory_order_acquire)) break;
        ssize_t rn = mulk_web_read_http_message(conn, req, req_cap, timeout_ms, &carry);
        if (rn <= 0) break;
        char saved_next = (carry > 0u) ? req[rn] : '\0';
        req[rn] = '\0';
        int64_t t0 = mulk_web_mono_us();

        /* HTTP/2 Prior Knowledge (`PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n`) */
        if (rn >= 24 && memcmp(req, "PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n", 24) == 0) {
            uint32_t stream_id = 1u;
            int need_ack = 0;
            const char* h2_method = "GET";
            MulkWebRoute* h2_rt = NULL;
            size_t pos = 24u;
            while (pos + 9u <= (size_t)rn) {
                const uint8_t* fh = (const uint8_t*)(req + pos);
                uint32_t flen = ((uint32_t)fh[0] << 16) | ((uint32_t)fh[1] << 8) | (uint32_t)fh[2];
                uint8_t ftype = fh[3];
                uint8_t fflags = fh[4];
                uint32_t fsid = (((uint32_t)fh[5] & 0x7Fu) << 24) | ((uint32_t)fh[6] << 16)
                              | ((uint32_t)fh[7] << 8) | (uint32_t)fh[8];
                if (pos + 9u + flen > (size_t)rn) break;
                if (ftype == 0x04u && (fflags & 0x01u) == 0u) need_ack = 1;
                if (ftype == 0x01u) {
                    if (fsid > 0u) stream_id = fsid;
                    h2_rt = mulk_web_match_h2_headers(fh + 9, flen, &h2_method);
                }
                pos += 9u + flen;
            }
            if (!h2_rt) h2_rt = mulk_web_match_route("GET", "/health");
            if (!h2_rt) h2_rt = mulk_web_match_route("GET", "/");
            if (h2_rt) {
                mulk_web_exec_route_capture(h2_rt, h2_method, h2_rt->pattern, body_buf, body_cap);
            } else {
                snprintf(body_buf, body_cap, "{\"http2\":\"ok\",\"alpn\":\"h2\"}");
            }
            (void)mulk_web_send_h2_conn(conn, stream_id, body_buf, need_ack, 1);
            if (!is_tls) {
                (void)shutdown(conn->fd, SHUT_WR);
                for (int d = 0; d < 4 && mulk_compat_sock_poll1(conn->fd, POLLIN, 30, NULL) > 0; ++d) {
                    char drain[512];
                    if (mulk_compat_sock_recv(conn->fd, drain, sizeof(drain), 0) <= 0) break;
                }
            }
            mulk_web_log_access_json(h2_method, h2_rt ? h2_rt->pattern : "/", 200, mulk_web_mono_us() - t0, 0, is_tls);
            break;
        }

        if (mulk_web_validate_h1_request(req) != 200) {
            static const char BAD[] =
                "HTTP/1.1 400 Bad Request\r\n"
                "Connection: close\r\n"
                "X-Content-Type-Options: nosniff\r\n"
                "\r\n{\"error\":\"malformed_http_framing\"}";
            (void)mulk_web_conn_send_all(conn, BAD, sizeof(BAD) - 1u);
            mulk_web_log_access_json("BAD", "/", 400, mulk_web_mono_us() - t0, 0, is_tls);
            break;
        }

        char method[16] = {0}, path[512] = {0}, ver[32] = "HTTP/1.1";
        char upgrade[64] = {0}, accept_hdr[128] = {0};
        mulk_web_parse_req_line(req, method, sizeof(method), path, sizeof(path), ver, sizeof(ver));
        mulk_req_query_buf[0] = '\0';
        char* qm = strchr(path, '?');
        if (qm) {
            snprintf(mulk_req_query_buf, sizeof(mulk_req_query_buf), "%s", qm + 1);
            *qm = '\0';
        }
        snprintf(mulk_req_path_buf, sizeof(mulk_req_path_buf), "%s", path);
        const char* hdr_end = strstr(req, "\r\n\r\n");
        if (hdr_end) {
            size_t hlen = (size_t)(hdr_end - req) + 4u;
            size_t hcopy = (hlen < sizeof(mulk_req_headers_buf)) ? hlen : (sizeof(mulk_req_headers_buf) - 1u);
            memcpy(mulk_req_headers_buf, req, hcopy);
            mulk_req_headers_buf[hcopy] = '\0';
            char te_hdr[64] = {0};
            if (mulk_ws_extract_header(mulk_req_headers_buf, "Transfer-Encoding", te_hdr, sizeof(te_hdr)) &&
                mulk_ws_find_ci(te_hdr, "chunked") != NULL) {
                size_t consumed = 0u;
                size_t raw_blen = ((size_t)rn > hlen) ? ((size_t)rn - hlen) : 0u;
                if (mulk_web_decode_chunked(hdr_end + 4, raw_blen, &consumed, 1) < 0) {
                    static const char BAD_CHK[] =
                        "HTTP/1.1 400 Bad Request\r\n"
                        "Connection: close\r\n"
                        "X-Content-Type-Options: nosniff\r\n"
                        "\r\n{\"error\":\"malformed_chunked_encoding\"}";
                    (void)mulk_web_conn_send_all(conn, BAD_CHK, sizeof(BAD_CHK) - 1u);
                    break;
                }
            } else {
                size_t raw_blen = ((size_t)rn > hlen) ? ((size_t)rn - hlen) : 0u;
                mulk_req_body_set(hdr_end + 4, raw_blen);
            }
        } else {
            snprintf(mulk_req_headers_buf, sizeof(mulk_req_headers_buf), "%s", req);
            mulk_req_body_reset();
        }

        int is_h2c_req = (!is_tls &&
                          mulk_ws_extract_header(req, "Upgrade", upgrade, sizeof(upgrade)) &&
                          mulk_ws_find_ci(upgrade, "h2c") != NULL);
        int is_ws_req = (!is_tls &&
                         mulk_ws_extract_header(req, "Upgrade", upgrade, sizeof(upgrade)) &&
                         mulk_ws_find_ci(upgrade, "websocket") != NULL);
        int is_sse_req = (mulk_ws_extract_header(req, "Accept", accept_hdr, sizeof(accept_hdr)) &&
                          mulk_ws_find_ci(accept_hdr, "text/event-stream") != NULL);

        if (is_h2c_req) {
            MulkWebRoute* matched_h2c = mulk_web_match_route(method, path);
            if (matched_h2c) {
                mulk_web_exec_route_capture(matched_h2c, method, path, body_buf, body_cap);
            } else {
                snprintf(body_buf, body_cap, "{\"h2c\":\"upgraded\"}");
            }
            static const char H2C_SW[] =
                "HTTP/1.1 101 Switching Protocols\r\n"
                "Connection: Upgrade\r\n"
                "Upgrade: h2c\r\n"
                "Alt-Svc: h3=\":443\"; ma=86400\r\n"
                "\r\n";
            (void)mulk_web_conn_send_all(conn, H2C_SW, sizeof(H2C_SW) - 1u);
            (void)mulk_web_send_h2_conn(conn, 1u, body_buf, 0, 1);
            (void)shutdown(conn->fd, SHUT_WR);
            for (int d = 0; d < 4 && mulk_compat_sock_poll1(conn->fd, POLLIN, 25, NULL) > 0; ++d) {
                char drain[256];
                if (mulk_compat_sock_recv(conn->fd, drain, sizeof(drain), 0) <= 0) break;
            }
            mulk_web_log_access_json(method, path, 101, mulk_web_mono_us() - t0, 0, is_tls);
            break;
        }

        MulkWebRoute* ws_rt = mulk_web_match_route("WS", path);
        if (is_ws_req && (ws_rt || mulk_web_match_route(method, path) == NULL)) {
            const char* hs = mulk_ws_handshake_response(req);
            (void)mulk_web_conn_send_all(conn, hs, strlen(hs));
            if (strstr(hs, "101 ") != NULL) {
                int64_t ch = mulk_ws_alloc_channel(path, conn->fd, 0);
                if (ch >= 0) {
                    const char* incoming = mulk_ws_recv_text(ch);
                    if (ws_rt && ws_rt->handler) ws_rt->handler();
                    char reply[640];
                    if (incoming[0]) {
                        char esc_path[256];
                        char esc_in[384];
                        mulk_web_json_escape(path, esc_path, sizeof(esc_path));
                        mulk_web_json_escape(incoming, esc_in, sizeof(esc_in));
                        snprintf(reply, sizeof(reply), "{\"ws\":\"ok\",\"path\":\"%s\",\"echo\":\"%s\"}", esc_path, esc_in);
                    } else {
                        snprintf(reply, sizeof(reply), "%s", (ws_rt && ws_rt->body[0]) ? ws_rt->body : "{\"ws\":\"ok\"}");
                    }
                    (void)mulk_ws_send_text(ch, reply);
                    (void)mulk_ws_close(ch, 1000);
                    conn->fd = -1; /* closed by mulk_ws_close */
                }
            }
            mulk_web_log_access_json("WS", path, 101, mulk_web_mono_us() - t0, 0, is_tls);
            break;
        }

        MulkWebRoute* sse_rt = mulk_web_match_route("SSE", path);
        if (sse_rt || is_sse_req) {
            char last_hdr[64];
            int64_t since_id = 0;
            if (mulk_ws_extract_header(req, "Last-Event-ID", last_hdr, sizeof(last_hdr))) {
                since_id = strtoll(last_hdr, NULL, 10);
            }
            int64_t sid = sse_rt ? sse_rt->sse_stream : -1;
            int temp_sid = 0;
            mulk_route_capture_buf[0] = '\0';
            if (sid < 0) {
                sid = mulk_sse_stream_open(path);
                temp_sid = 1;
                if (sid >= 0) (void)mulk_sse_publish(sid, "ready", "{\"stream\":\"live\"}", 2500);
            } else if (sse_rt && sse_rt->handler) {
                mulk_route_capture_on = 1;
                sse_rt->handler();
                mulk_route_capture_on = 0;
            }
            const char* hdrs = mulk_sse_response_headers("");
            const char* events = (mulk_route_capture_buf[0] &&
                                  (strstr(mulk_route_capture_buf, "id:") != NULL ||
                                   strstr(mulk_route_capture_buf, "event:") != NULL ||
                                   strstr(mulk_route_capture_buf, "data:") != NULL))
                               ? mulk_route_capture_buf
                               : ((sid >= 0) ? mulk_sse_poll_since(sid, since_id) : "");
            (void)mulk_web_conn_send_all(conn, hdrs, strlen(hdrs));
            if (events[0]) (void)mulk_web_conn_send_all(conn, events, strlen(events));
            if (temp_sid && sid >= 0) (void)mulk_sse_stream_close(sid);
            mulk_web_log_access_json("SSE", path, 200, mulk_web_mono_us() - t0, 0, is_tls);
            break;
        }

        MulkWebRoute* matched = mulk_web_match_route(method, path);
        int status = 404;
        const char* receipt = "none";
        mulk_web_active_conn = (void*)conn;
        mulk_web_active_rx_backend = rx_backend;
        mulk_web_stream_active = 0;
        const char* out_body_ptr = body_buf;
        size_t out_body_len = 0u;
        if (matched) {
            mulk_web_exec_route_capture(matched, method, path, body_buf, body_cap);
            status = (mulk_web_req_status > 0) ? mulk_web_req_status : matched->status;
            if (!mulk_web_stream_active) {
                out_body_ptr = mulk_web_resolve_captured_body(matched, method, path, body_buf, body_cap, &out_body_len);
            } else {
                out_body_len = strlen(body_buf);
            }
            if (matched->has_receipt) {
                receipt = mulk_web_scitt_receipt(matched->pattern, out_body_ptr);
            }
        } else {
            mulk_web_req_status = 0;
            mulk_web_resp_ctype[0] = '\0';
            mulk_web_resp_custom_headers[0] = '\0';
            if (!mulk_web_builtin_health(method, path, rx_backend, workers, route_count, &status, body_buf, body_cap)) {
                status = 404;
                snprintf(body_buf, body_cap, "{\"error\":\"not_found\"}");
            }
            out_body_len = strlen(body_buf);
        }
        mulk_web_active_conn = NULL;
        if (mulk_web_stream_active) {
            mulk_web_stream_finish(conn);
            mulk_web_stream_active = 0;
            mulk_web_log_access_json(method, path, status, mulk_web_mono_us() - t0, 0, is_tls);
            break;
        }
        const char* status_txt = mulk_web_status_text(status);
        const char* wire_ver = mulk_hm_detect_version(req);
        if (strncmp(wire_ver, "HTTP/", 5) != 0) wire_ver = "HTTP/1.1";

        int keep_alive = mulk_web_wants_keepalive(req, wire_ver);
        if (atomic_load_explicit(&mulk_web_stop_requested, memory_order_acquire) || req_idx + 1 >= ka_max) {
            keep_alive = 0;
        }
        if (out_body_len + 2048u >= resp_cap) {
            const char* ctype = mulk_web_resp_ctype[0]
                ? mulk_web_resp_ctype
                : ((out_body_ptr[0] == '<') ? "text/html; charset=utf-8" : "application/json");
            const char* csp = (out_body_ptr[0] == '<') ? "default-src 'self' 'unsafe-inline'" : "default-src 'none'";
            const char* xhdrs = mulk_web_resp_custom_headers[0] ? mulk_web_resp_custom_headers : "";
            int hl = snprintf(
                resp, resp_cap,
                "%s %d %s\r\n"
                "Strict-Transport-Security: max-age=63072000; includeSubDomains\r\n"
                "Content-Security-Policy: %s\r\n"
                "X-Content-Type-Options: nosniff\r\n"
                "X-Frame-Options: DENY\r\n"
                "Referrer-Policy: no-referrer\r\n"
                "Permissions-Policy: geolocation=(), microphone=()\r\n"
                "Cache-Control: no-store\r\n"
                "Alt-Svc: h3=\":443\"; ma=86400\r\n"
                "X-Mulk-Http-Version: %s\r\n"
                "X-Mulk-Reactor: %s\r\n"
                "X-SCITT-Receipt: %s\r\n"
                "%sContent-Type: %s\r\n"
                "Content-Length: %zu\r\n"
                "Connection: %s\r\n\r\n",
                wire_ver, status, status_txt, csp, wire_ver,
                rx_backend ? rx_backend : "poll", receipt ? receipt : "none",
                xhdrs, ctype, out_body_len, keep_alive ? "keep-alive" : "close"
            );
            if (hl <= 0 || mulk_web_conn_send_all(conn, resp, (size_t)hl) < 0 ||
                mulk_web_conn_send_all(conn, out_body_ptr, out_body_len) < 0) {
                keep_alive = 0;
            }
        } else {
            int rn_out = mulk_web_format_http_response_ka(
                resp, resp_cap, wire_ver, status, status_txt, rx_backend, receipt, out_body_ptr, 1,
                keep_alive, ka_timeout_s, ka_max
            );
            if (rn_out > 0) {
                size_t send_len = ((size_t)rn_out < resp_cap) ? (size_t)rn_out : (resp_cap - 1u);
                if (mulk_web_conn_send_all(conn, resp, send_len) < 0) keep_alive = 0;
            }
        }
        mulk_web_log_access_json(method, path, status, mulk_web_mono_us() - t0, keep_alive, is_tls);
        if (!keep_alive) break;
        if (carry > 0u) {
            req[rn] = saved_next;
            memmove(req, req + rn, carry);
            req[carry] = '\0';
        }
    }
}

#define MULK_WEB_QUEUE_CAP 1024
#define MULK_WORKER_MAX_SLOTS 256
typedef struct {
    pthread_mutex_t mu;
    pthread_cond_t  cv;
    int fds[MULK_WEB_QUEUE_CAP];
    int head;
    int tail;
    int count;
    int shutdown;
    const char* rx_backend;
    int workers;
    int route_count;
    int timeout_ms;
    void* tls_ctx;
} MulkServePool;

static inline int mulk_web_send_fd_nb(int fd, const char* data, size_t len) {
    size_t sent = 0;
    while (sent < len) {
        ssize_t n = mulk_compat_sock_send(fd, data + sent, len - sent, 0);
        if (n > 0) {
            sent += (size_t)n;
            continue;
        }
        if (n < 0 && (mulk_compat_sock_last_wouldblock() || mulk_compat_sock_last_eintr())) {
            if (mulk_compat_sock_poll1(fd, POLLOUT, 200, NULL) <= 0) return -1;
            continue;
        }
        return -1;
    }
    return 0;
}

static inline size_t mulk_web_u64_dec(char* out, uint64_t v) {
    char rev[24];
    size_t n = 0;
    do {
        rev[n++] = (char)('0' + (v % 10ULL));
        v /= 10ULL;
    } while (v > 0ULL);
    for (size_t i = 0; i < n; ++i) out[i] = rev[n - 1u - i];
    return n;
}

static inline int mulk_web_format_h1_fast(
    char* out, size_t cap, const char* version, int status, const char* status_txt,
    const char* rx_backend, const char* receipt, const char* body, size_t blen,
    int keep_alive, int ka_timeout_s, int ka_max
) {
    const char* ver = (version && version[0]) ? version : "HTTP/1.1";
    const char* b = body ? body : "{\"ok\":true}";
    int is_html = (blen >= 9u && memcmp(b, "<!DOCTYPE", 9) == 0) ||
                  (blen >= 5u && (memcmp(b, "<html", 5) == 0 || memcmp(b, "<HTML", 5) == 0));

    static const char SEC_JSON[] =
        "Strict-Transport-Security: max-age=63072000; includeSubDomains\r\n"
        "Content-Security-Policy: default-src 'none'\r\n"
        "X-Content-Type-Options: nosniff\r\n"
        "X-Frame-Options: DENY\r\n"
        "Referrer-Policy: no-referrer\r\n"
        "Permissions-Policy: geolocation=(), microphone=()\r\n"
        "Cache-Control: no-store\r\n"
        "Alt-Svc: h3=\":443\"; ma=86400\r\n";
    static const char SEC_HTML[] =
        "Strict-Transport-Security: max-age=63072000; includeSubDomains\r\n"
        "Content-Security-Policy: default-src 'self' 'unsafe-inline'\r\n"
        "X-Content-Type-Options: nosniff\r\n"
        "X-Frame-Options: DENY\r\n"
        "Referrer-Policy: no-referrer\r\n"
        "Permissions-Policy: geolocation=(), microphone=()\r\n"
        "Cache-Control: no-store\r\n"
        "Alt-Svc: h3=\":443\"; ma=86400\r\n";
    const char* sec = is_html ? SEC_HTML : SEC_JSON;
    size_t sec_len = is_html ? (sizeof(SEC_HTML) - 1u) : (sizeof(SEC_JSON) - 1u);

    const char* rx = rx_backend ? rx_backend : "poll";
    const char* rcpt = receipt ? receipt : "none";
    const char* ctype = is_html ? "text/html; charset=utf-8" : "application/json";
    size_t ctype_len = is_html ? 24u : 16u;
    size_t vlen = strlen(ver);
    size_t stlen = strlen(status_txt);
    size_t rxlen = strlen(rx);
    size_t rcptlen = strlen(rcpt);

    if (mulk_web_resp_ctype[0] || mulk_web_resp_custom_headers[0] ||
        cap < 512u + vlen * 2u + stlen + sec_len + rxlen + rcptlen + blen) {
        return mulk_web_format_http_response_ka(
            out, cap, ver, status, status_txt, rx, rcpt, b, 1, keep_alive, ka_timeout_s, ka_max
        );
    }
    char* p = out;
    if (status == 200 && vlen == 8u && memcmp(ver, "HTTP/1.1", 8) == 0) {
        memcpy(p, "HTTP/1.1 200 OK\r\n", 17); p += 17;
    } else {
        memcpy(p, ver, vlen); p += vlen;
        *p++ = ' ';
        p += mulk_web_u64_dec(p, (uint64_t)(status > 0 ? status : 200));
        *p++ = ' ';
        memcpy(p, status_txt, stlen); p += stlen;
        *p++ = '\r'; *p++ = '\n';
    }
    memcpy(p, sec, sec_len); p += sec_len;

    memcpy(p, "X-Mulk-Http-Version: ", 21); p += 21;
    memcpy(p, ver, vlen); p += vlen;
    memcpy(p, "\r\nX-Mulk-Reactor: ", 18); p += 18;
    memcpy(p, rx, rxlen); p += rxlen;
    memcpy(p, "\r\nX-SCITT-Receipt: ", 19); p += 19;
    memcpy(p, rcpt, rcptlen); p += rcptlen;
    memcpy(p, "\r\nContent-Type: ", 16); p += 16;
    memcpy(p, ctype, ctype_len); p += ctype_len;
    memcpy(p, "\r\nContent-Length: ", 18); p += 18;
    p += mulk_web_u64_dec(p, (uint64_t)blen);

    if (keep_alive) {
        int to = ka_timeout_s > 0 ? ka_timeout_s : 5;
        int mx = ka_max > 0 ? ka_max : 100;
        if (to == 5 && mx == 10000) {
            static const char KA_DEF[] = "\r\nConnection: keep-alive\r\nKeep-Alive: timeout=5, max=10000\r\n\r\n";
            memcpy(p, KA_DEF, sizeof(KA_DEF) - 1u); p += sizeof(KA_DEF) - 1u;
        } else {
            memcpy(p, "\r\nConnection: keep-alive\r\nKeep-Alive: timeout=", 46); p += 46;
            p += mulk_web_u64_dec(p, (uint64_t)to);
            memcpy(p, ", max=", 6); p += 6;
            p += mulk_web_u64_dec(p, (uint64_t)mx);
            memcpy(p, "\r\n\r\n", 4); p += 4;
        }
    } else {
        memcpy(p, "\r\nConnection: close\r\n\r\n", 23); p += 23;
    }
    if (blen > 0u) {
        memcpy(p, b, blen);
        p += blen;
    }
    *p = '\0';
    return (int)(p - out);
}

typedef struct {
    int valid;
    int handoff;
    int wants_close;
    int wants_ka;
    int is_chunked;
    size_t hdr_bytes;
    size_t content_len;
    char method[16];
    char path[512];
    char ver[32];
} MulkH1Parsed;

static inline int mulk_web_contains_ci_n(const char* hay, size_t hlen, const char* needle, size_t nlen) {
    if (nlen == 0u) return 1;
    if (hlen < nlen) return 0;
    for (size_t i = 0; i + nlen <= hlen; ++i) {
        size_t j = 0;
        while (j < nlen) {
            unsigned char ca = (unsigned char)hay[i + j];
            unsigned char cb = (unsigned char)needle[j];
            if (ca >= 'A' && ca <= 'Z') ca = (unsigned char)(ca + ('a' - 'A'));
            if (ca != cb) break;
            j++;
        }
        if (j == nlen) return 1;
    }
    return 0;
}

/* Single-pass strict anti-smuggling parser + framing extractor:
 * Returns 1 if complete header block found & parsed into `out` (check `out->valid`), 0 if incomplete headers. */
static inline int mulk_web_scan_h1_fast(const char* buf, size_t fill, MulkH1Parsed* out) {
    memset(out, 0, sizeof(*out));
    const char* hdr_end = NULL;
    size_t sep_len = 0u;
    size_t scan_lim = (fill <= 16384u) ? fill : 16384u;
    const char* scan_p = buf;
    const char* scan_end = buf + scan_lim;
    while (scan_p < scan_end) {
        const char* nl = (const char*)memchr(scan_p, '\n', (size_t)(scan_end - scan_p));
        if (!nl) break;
        if (nl + 1 < buf + fill && nl[1] == '\n') {
            hdr_end = nl;
            sep_len = 2u;
            break;
        }
        if (nl > buf && nl[-1] == '\r' && nl + 2 < buf + fill && nl[1] == '\r' && nl[2] == '\n') {
            hdr_end = nl - 1;
            sep_len = 4u;
            break;
        }
        scan_p = nl + 1;
    }
    if (!hdr_end) {
        if (fill > 16384u) {
            out->valid = 0;
            out->hdr_bytes = fill;
            return 1;
        }
        return 0;
    }

    size_t hdr_len = (size_t)(hdr_end - buf);
    out->hdr_bytes = hdr_len + sep_len;
    if (hdr_len > 16384u) { out->valid = 0; return 1; }

    int seen_cl = 0;
    int seen_te = 0;
    int line_no = 0;
    size_t pos = 0;
    memcpy(out->ver, "HTTP/1.1", 9);

    while (pos < hdr_len) {
        size_t line_start = pos;
        const char* nl = (const char*)memchr(buf + pos, '\n', hdr_len - pos);
        pos = nl ? (size_t)(nl - buf) : hdr_len;
        size_t line_end = pos;
        if (line_end > line_start && buf[line_end - 1u] == '\r') line_end--;
        if (nl) pos++;

        size_t len = line_end - line_start;
        if (len == 0u) break;
        const char* line = buf + line_start;
        if (memchr(line, '\r', len) != NULL) { out->valid = 0; return 1; }

        if (line_no == 0) {
            const char* sp1 = (const char*)memchr(line, ' ', len);
            if (!sp1 || sp1 == line) { out->valid = 0; return 1; }
            size_t ml = (size_t)(sp1 - line);
            if (ml >= sizeof(out->method)) ml = sizeof(out->method) - 1u;
            memcpy(out->method, line, ml);
            out->method[ml] = '\0';

            const char* p = sp1 + 1;
            const char* lend = line + len;
            while (p < lend && *p == ' ') p++;
            const char* sp2 = (const char*)memchr(p, ' ', (size_t)(lend - p));
            if (!sp2 || sp2 == p) { out->valid = 0; return 1; }
            size_t pl = (size_t)(sp2 - p);
            if (pl >= sizeof(out->path)) pl = sizeof(out->path) - 1u;
            memcpy(out->path, p, pl);
            out->path[pl] = '\0';

            const char* vp = sp2 + 1;
            while (vp < lend && *vp == ' ') vp++;
            const char* vend = vp;
            while (vend < lend && *vend != ' ') vend++;
            size_t vl = (size_t)(vend - vp);
            if (vl > 0u) {
                if (vl >= sizeof(out->ver)) vl = sizeof(out->ver) - 1u;
                memcpy(out->ver, vp, vl);
                out->ver[vl] = '\0';
            }
            line_no++;
            continue;
        }
        line_no++;

        if (line[0] == ' ' || line[0] == '\t') { out->valid = 0; return 1; }
        const char* colon = (const char*)memchr(line, ':', len);
        if (!colon || colon == line || colon[-1] == ' ' || colon[-1] == '\t') { out->valid = 0; return 1; }

        size_t name_len = (size_t)(colon - line);
        const char* v = colon + 1;
        const char* vend = line + len;
        while (v < vend && (*v == ' ' || *v == '\t')) v++;
        size_t vlen = (size_t)(vend - v);

        if (name_len == 14u && mulk_web_strncasecmp(line, "Content-Length", 14) == 0) {
            seen_cl++;
            if (seen_cl > 1 || v >= vend) { out->valid = 0; return 1; }
            size_t cl = 0;
            for (const char* p = v; p < vend; ++p) {
                if (*p == ' ' || *p == '\t') continue;
                if (*p < '0' || *p > '9') { out->valid = 0; return 1; }
                cl = cl * 10u + (size_t)(*p - '0');
            }
            out->content_len = cl;
        } else if (name_len == 17u && mulk_web_strncasecmp(line, "Transfer-Encoding", 17) == 0) {
            seen_te++;
            if (mulk_web_contains_ci_n(v, vlen, "chunked", 7)) out->is_chunked = 1;
        } else if (name_len == 10u && mulk_web_strncasecmp(line, "Connection", 10) == 0) {
            if (mulk_web_contains_ci_n(v, vlen, "close", 5)) out->wants_close = 1;
            else if (mulk_web_contains_ci_n(v, vlen, "keep-alive", 10)) out->wants_ka = 1;
        } else if (name_len == 7u && mulk_web_strncasecmp(line, "Upgrade", 7) == 0) {
            if (mulk_web_contains_ci_n(v, vlen, "h2c", 3) ||
                mulk_web_contains_ci_n(v, vlen, "websocket", 9)) {
                out->handoff = 1;
            }
        } else if (name_len == 6u && mulk_web_strncasecmp(line, "Accept", 6) == 0) {
            if (mulk_web_contains_ci_n(v, vlen, "text/event-stream", 17)) {
                out->handoff = 1;
            }
        }
        if (seen_cl > 0 && seen_te > 0) { out->valid = 0; return 1; }
    }
    out->valid = (line_no >= 1) ? 1 : 0;
    return 1;
}

static inline int mulk_web_serve_fast_h1(
    int fd, char* req, size_t rn, const MulkH1Parsed* hp, const char* rx_backend, int workers, int route_count,
    int ka_timeout_s, int ka_max, int req_idx,
    char* body_buf, size_t body_cap, char* resp, size_t resp_cap,
    int* out_keep_alive, int* out_handoff
) {
    *out_handoff = 0;
    *out_keep_alive = 1;
    if (rn >= 24u && memcmp(req, "PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n", 24) == 0) {
        *out_handoff = 1;
        return 0;
    }
    int64_t t0 = atomic_load_explicit(&mulk_web_log_json_cached, memory_order_relaxed) == 1 ? mulk_web_mono_us() : 0;
    if (!hp->valid) {
        static const char BAD[] =
            "HTTP/1.1 400 Bad Request\r\n"
            "Connection: close\r\n"
            "X-Content-Type-Options: nosniff\r\n"
            "\r\n{\"error\":\"malformed_http_framing\"}";
        (void)mulk_web_send_fd_nb(fd, BAD, sizeof(BAD) - 1u);
        *out_keep_alive = 0;
        return 0;
    }
    char path[512];
    size_t plen0 = strlen(hp->path);
    if (plen0 >= sizeof(path)) plen0 = sizeof(path) - 1u;
    memcpy(path, hp->path, plen0 + 1u);
    if (hp->handoff || mulk_web_match_route("SSE", path) != NULL) {
        *out_handoff = 1;
        return 0;
    }
    mulk_req_query_buf[0] = '\0';
    char* qm = strchr(path, '?');
    if (qm) {
        size_t ql = strlen(qm + 1);
        if (ql >= sizeof(mulk_req_query_buf)) ql = sizeof(mulk_req_query_buf) - 1u;
        memcpy(mulk_req_query_buf, qm + 1, ql);
        mulk_req_query_buf[ql] = '\0';
        *qm = '\0';
        plen0 = (size_t)(qm - path);
    }
    size_t rp_len = plen0 < sizeof(mulk_req_path_buf) ? plen0 : (sizeof(mulk_req_path_buf) - 1u);
    memcpy(mulk_req_path_buf, path, rp_len);
    mulk_req_path_buf[rp_len] = '\0';
    size_t hlen_fast = (hp->hdr_bytes < sizeof(mulk_req_headers_buf)) ? hp->hdr_bytes : (sizeof(mulk_req_headers_buf) - 1u);
    memcpy(mulk_req_headers_buf, req, hlen_fast);
    mulk_req_headers_buf[hlen_fast] = '\0';
    if (hp->is_chunked && rn > hp->hdr_bytes) {
        size_t consumed = 0u;
        if (mulk_web_decode_chunked(req + hp->hdr_bytes, rn - hp->hdr_bytes, &consumed, 1) < 0) {
            static const char BAD_CHK[] =
                "HTTP/1.1 400 Bad Request\r\n"
                "Connection: close\r\n"
                "X-Content-Type-Options: nosniff\r\n"
                "\r\n{\"error\":\"malformed_chunked_encoding\"}";
            (void)mulk_web_send_fd_nb(fd, BAD_CHK, sizeof(BAD_CHK) - 1u);
            *out_keep_alive = 0;
            return 0;
        }
    } else if (hp->content_len > 0u && rn > hp->hdr_bytes) {
        mulk_req_body_set(req + hp->hdr_bytes, rn - hp->hdr_bytes);
    } else {
        mulk_req_body_reset();
    }

    MulkWebConn fast_conn = { fd, NULL, 5000 };
    MulkWebRoute* matched = mulk_web_match_route(hp->method, path);
    int status = 404;
    const char* receipt = "none";
    mulk_web_active_conn = (void*)&fast_conn;
    mulk_web_active_rx_backend = rx_backend;
    mulk_web_stream_active = 0;
    const char* out_body_ptr = body_buf;
    size_t blen = 0u;
    if (matched) {
        mulk_web_exec_route_capture(matched, hp->method, path, body_buf, body_cap);
        status = (mulk_web_req_status > 0) ? mulk_web_req_status : matched->status;
        if (!mulk_web_stream_active) {
            out_body_ptr = mulk_web_resolve_captured_body(matched, hp->method, path, body_buf, body_cap, &blen);
        } else {
            blen = strlen(body_buf);
        }
        if (matched->has_receipt) {
            receipt = mulk_web_scitt_receipt(matched->pattern, out_body_ptr);
        }
    } else {
        mulk_web_req_status = 0;
        mulk_web_resp_ctype[0] = '\0';
        mulk_web_resp_custom_headers[0] = '\0';
        if (!mulk_web_builtin_health(hp->method, path, rx_backend, workers, route_count, &status, body_buf, body_cap)) {
            status = 404;
            static const char NF[] = "{\"error\":\"not_found\"}";
            memcpy(body_buf, NF, sizeof(NF));
        }
        blen = strlen(body_buf);
    }
    mulk_web_active_conn = NULL;
    if (mulk_web_stream_active) {
        mulk_web_stream_finish(&fast_conn);
        mulk_web_stream_active = 0;
        if (t0 > 0) mulk_web_log_access_json(hp->method, path, status, mulk_web_mono_us() - t0, 0, 0);
        *out_keep_alive = 0;
        return 0;
    }
    const char* status_txt = mulk_web_status_text(status);
    const char* wire_ver = (memcmp(hp->ver, "HTTP/", 5) == 0) ? hp->ver : "HTTP/1.1";
    int keep_alive = hp->wants_close ? 0 : (hp->wants_ka ? 1 : (strcmp(wire_ver, "HTTP/1.0") == 0 ? 0 : 1));
    if (atomic_load_explicit(&mulk_web_stop_requested, memory_order_acquire) || req_idx + 1 >= ka_max) {
        keep_alive = 0;
    }
    if (blen + 2048u >= resp_cap) {
        const char* ctype = mulk_web_resp_ctype[0]
            ? mulk_web_resp_ctype
            : ((out_body_ptr[0] == '<') ? "text/html; charset=utf-8" : "application/json");
        const char* csp = (out_body_ptr[0] == '<') ? "default-src 'self' 'unsafe-inline'" : "default-src 'none'";
        const char* xhdrs = mulk_web_resp_custom_headers[0] ? mulk_web_resp_custom_headers : "";
        int hl = snprintf(
            resp, resp_cap,
            "%s %d %s\r\n"
            "Strict-Transport-Security: max-age=63072000; includeSubDomains\r\n"
            "Content-Security-Policy: %s\r\n"
            "X-Content-Type-Options: nosniff\r\n"
            "X-Frame-Options: DENY\r\n"
            "Referrer-Policy: no-referrer\r\n"
            "Permissions-Policy: geolocation=(), microphone=()\r\n"
            "Cache-Control: no-store\r\n"
            "Alt-Svc: h3=\":443\"; ma=86400\r\n"
            "X-Mulk-Http-Version: %s\r\n"
            "X-Mulk-Reactor: %s\r\n"
            "X-SCITT-Receipt: %s\r\n"
            "%sContent-Type: %s\r\n"
            "Content-Length: %zu\r\n"
            "Connection: %s\r\n\r\n",
            wire_ver, status, status_txt, csp, wire_ver,
            rx_backend ? rx_backend : "poll", receipt ? receipt : "none",
            xhdrs, ctype, blen, keep_alive ? "keep-alive" : "close"
        );
        if (hl <= 0 || mulk_web_send_fd_nb(fd, resp, (size_t)hl) < 0 ||
            mulk_web_send_fd_nb(fd, out_body_ptr, blen) < 0) {
            keep_alive = 0;
        }
    } else {
        int rn_out = mulk_web_format_h1_fast(
            resp, resp_cap, wire_ver, status, status_txt, rx_backend, receipt, out_body_ptr, blen,
            keep_alive, ka_timeout_s, ka_max
        );
        if (rn_out > 0) {
            size_t send_len = ((size_t)rn_out < resp_cap) ? (size_t)rn_out : (resp_cap - 1u);
            if (mulk_web_send_fd_nb(fd, resp, send_len) < 0) keep_alive = 0;
        }
    }
    if (t0 > 0) mulk_web_log_access_json(hp->method, path, status, mulk_web_mono_us() - t0, keep_alive, 0);
    *out_keep_alive = keep_alive;
    return 0;
}

#if defined(__APPLE__) || defined(__FreeBSD__) || defined(__linux__)
typedef struct {
    int in_use;
    int fd;
    char* req;
    size_t cap;
    size_t fill;
    int reqs;
    int64_t last_ms;
} MulkMuxSlot;

typedef struct {
    int mux_fd;
    int wake[2];
    atomic_int wake_pending;
    pthread_mutex_t mu;
    int pending[512];
    int phead;
    int ptail;
    int pcount;
    int shutdown;
    int drain_active;
    const char* rx_backend;
    int workers;
    int route_count;
    int timeout_ms;
} MulkMuxWorker;

static inline void mulk_mux_reg_fd(int mux_fd, int fd, intptr_t udata) {
#if defined(__APPLE__) || defined(__FreeBSD__)
    struct kevent ev;
    EV_SET(&ev, (uintptr_t)fd, EVFILT_READ, EV_ADD | EV_ENABLE, 0, 0, (void*)udata);
    (void)kevent(mux_fd, &ev, 1, NULL, 0, NULL);
#elif defined(__linux__)
    struct epoll_event ev;
    ev.events = EPOLLIN;
    ev.data.u64 = (uint64_t)udata;
    (void)epoll_ctl(mux_fd, EPOLL_CTL_ADD, fd, &ev);
#else
    (void)mux_fd; (void)fd; (void)udata;
#endif
}

static inline void mulk_mux_del_fd(int mux_fd, int fd) {
#if defined(__APPLE__) || defined(__FreeBSD__)
    struct kevent ev;
    EV_SET(&ev, (uintptr_t)fd, EVFILT_READ, EV_DELETE, 0, 0, NULL);
    (void)kevent(mux_fd, &ev, 1, NULL, 0, NULL);
#elif defined(__linux__)
    (void)epoll_ctl(mux_fd, EPOLL_CTL_DEL, fd, NULL);
#else
    (void)mux_fd; (void)fd;
#endif
}

static inline void mulk_mux_close_slot(int mux_fd, MulkMuxSlot* s, int* active_count) {
    if (!s->in_use) return;
    if (s->fd >= 0) {
        mulk_mux_del_fd(mux_fd, s->fd);
        close(s->fd);
    }
    if (s->req) { free(s->req); s->req = NULL; }
    s->in_use = 0;
    s->fd = -1;
    s->cap = 0;
    s->fill = 0;
    s->reqs = 0;
    if (*active_count > 0) (*active_count)--;
}

static void* mulk_web_mux_worker_main(void* arg) {
    MulkMuxWorker* w = (MulkMuxWorker*)arg;
    MulkMuxSlot* slots = (MulkMuxSlot*)calloc(MULK_WORKER_MAX_SLOTS, sizeof(MulkMuxSlot));
    char* body_buf = (char*)malloc(65536u);
    char* resp = (char*)malloc(73728u);
    char* handoff_req = (char*)malloc(65536u);
    if (!slots || !body_buf || !resp || !handoff_req) {
        free(slots); free(body_buf); free(resp); free(handoff_req);
        return NULL;
    }
    int active = 0;
    int ka_timeout_s = (w->timeout_ms + 999) / 1000;
    if (ka_timeout_s < 1) ka_timeout_s = 1;
    const int ka_max = 10000;

    mulk_mux_reg_fd(w->mux_fd, w->wake[0], -1);

    for (;;) {
        int shut = 0;
        int drain = 0;
        pthread_mutex_lock(&w->mu);
        while (w->pcount > 0 && active < MULK_WORKER_MAX_SLOTS) {
            int cli = w->pending[w->phead];
            w->phead = (w->phead + 1) % 512;
            w->pcount--;
            int found = -1;
            for (int i = 0; i < MULK_WORKER_MAX_SLOTS; ++i) {
                if (!slots[i].in_use) { found = i; break; }
            }
            if (found >= 0) {
                char* sbuf = (char*)malloc(8192u);
                if (!sbuf) {
                    close(cli);
                } else {
                    slots[found].in_use = 1;
                    slots[found].fd = cli;
                    slots[found].req = sbuf;
                    slots[found].cap = 8192u;
                    slots[found].fill = 0;
                    slots[found].reqs = 0;
                    slots[found].last_ms = mulk_web_now_ms();
                    active++;
                    mulk_mux_reg_fd(w->mux_fd, cli, (intptr_t)found);
                }
            } else {
                close(cli);
            }
        }
        shut = w->shutdown;
        drain = w->drain_active;
        pthread_mutex_unlock(&w->mu);

        if (atomic_load_explicit(&mulk_web_stop_requested, memory_order_acquire)) break;
        if (shut && (!drain || active == 0)) break;

#if defined(__APPLE__) || defined(__FreeBSD__)
        struct kevent evs[64];
        struct timespec ts = { 0, 50000000L };
        int nev = kevent(w->mux_fd, NULL, 0, evs, 64, &ts);
#elif defined(__linux__)
        struct epoll_event evs[64];
        int nev = epoll_wait(w->mux_fd, evs, 64, 50);
#else
        int nev = 0;
#endif
        int64_t now_ms = mulk_web_now_ms();
        for (int e = 0; e < nev; ++e) {
#if defined(__APPLE__) || defined(__FreeBSD__)
            intptr_t tag = (intptr_t)evs[e].udata;
            int eof_flag = (evs[e].flags & EV_EOF) != 0;
#elif defined(__linux__)
            intptr_t tag = (intptr_t)evs[e].data.u64;
            int eof_flag = (evs[e].events & (EPOLLHUP | EPOLLERR)) != 0;
#else
            intptr_t tag = -1;
            int eof_flag = 0;
#endif
            if (tag == -1) {
                char drain_b[64];
                while (read(w->wake[0], drain_b, sizeof(drain_b)) > 0) {}
                atomic_store_explicit(&w->wake_pending, 0, memory_order_release);
                continue;
            }
            if (tag < 0 || tag >= MULK_WORKER_MAX_SLOTS || !slots[tag].in_use) continue;
            MulkMuxSlot* s = &slots[tag];
            int closed_peer = 0;
            for (;;) {
                if (s->fill + 1u >= s->cap) {
                    if (s->cap >= 4194304u) break;
                    size_t ncap = s->cap * 2u;
                    char* nbuf = (char*)realloc(s->req, ncap);
                    if (!nbuf) break;
                    s->req = nbuf;
                    s->cap = ncap;
                }
                ssize_t r = recv(s->fd, s->req + s->fill, s->cap - 1u - s->fill, 0);
                if (r > 0) {
                    s->fill += (size_t)r;
                    s->last_ms = now_ms;
                } else if (r == 0) {
                    closed_peer = 1;
                    break;
                } else {
                    if (errno == EINTR) continue;
                    if (errno != EAGAIN && errno != EWOULDBLOCK) closed_peer = 1;
                    break;
                }
            }
            while (s->in_use && s->fill > 0u) {
                s->req[s->fill] = '\0';
                if (s->fill >= 24u && memcmp(s->req, "PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n", 24) == 0) {
                    int hfd = s->fd;
                    size_t hfill = (s->fill < 65535u) ? s->fill : 65535u;
                    memcpy(handoff_req, s->req, hfill);
                    handoff_req[hfill] = '\0';
                    mulk_mux_del_fd(w->mux_fd, hfd);
                    s->fd = -1;
                    mulk_mux_close_slot(w->mux_fd, s, &active);
                    int fl = fcntl(hfd, F_GETFL, 0);
                    if (fl >= 0) (void)fcntl(hfd, F_SETFL, fl & ~O_NONBLOCK);
                    mulk_web_set_sock_timeouts(hfd, w->timeout_ms);
                    MulkWebConn hc = { hfd, NULL, w->timeout_ms };
                    /* Re-run existing handler over buffered HTTP/2 bytes via fresh temp handle */
                    if (hfill >= 24u) {
                        uint32_t sid = 1u; int ack = 0; const char* h2m = "GET"; MulkWebRoute* h2r = NULL;
                        size_t pos = 24u;
                        while (pos + 9u <= hfill) {
                            const uint8_t* fh = (const uint8_t*)(handoff_req + pos);
                            uint32_t flen = ((uint32_t)fh[0] << 16) | ((uint32_t)fh[1] << 8) | (uint32_t)fh[2];
                            if (pos + 9u + flen > hfill) break;
                            if (fh[3] == 0x04u && (fh[4] & 0x01u) == 0u) ack = 1;
                            if (fh[3] == 0x01u) {
                                uint32_t fsid = (((uint32_t)fh[5] & 0x7Fu) << 24) | ((uint32_t)fh[6] << 16) | ((uint32_t)fh[7] << 8) | (uint32_t)fh[8];
                                if (fsid > 0u) sid = fsid;
                                h2r = mulk_web_match_h2_headers(fh + 9, flen, &h2m);
                            }
                            pos += 9u + flen;
                        }
                        if (!h2r) h2r = mulk_web_match_route("GET", "/health");
                        if (!h2r) h2r = mulk_web_match_route("GET", "/");
                        if (h2r) mulk_web_exec_route_capture(h2r, h2m, h2r->pattern, body_buf, 65536u);
                        else snprintf(body_buf, 65536u, "{\"http2\":\"ok\",\"alpn\":\"h2\"}");
                        (void)mulk_web_send_h2_conn(&hc, sid, body_buf, ack, 1);
                        (void)shutdown(hfd, SHUT_WR);
                    }
                    close(hfd);
                    break;
                }
                MulkH1Parsed hp;
                if (!mulk_web_scan_h1_fast(s->req, s->fill, &hp)) break;
                size_t msg_len = hp.hdr_bytes;
                if (hp.valid) {
                    if (hp.is_chunked) {
                        size_t c_cons = 0u;
                        int cr = mulk_web_decode_chunked(s->req + hp.hdr_bytes, s->fill - hp.hdr_bytes, &c_cons, 0);
                        if (cr == 0) break;
                        if (cr < 0) {
                            hp.valid = 0;
                            msg_len = s->fill;
                        } else {
                            msg_len = hp.hdr_bytes + c_cons;
                        }
                    } else {
                        msg_len = hp.hdr_bytes + hp.content_len;
                        if (msg_len > s->fill) break;
                    }
                } else {
                    if (msg_len > s->fill) msg_len = s->fill;
                }
                char saved = s->req[msg_len];
                s->req[msg_len] = '\0';
                int ka = 1, handoff = 0;
                (void)mulk_web_serve_fast_h1(
                    s->fd, s->req, msg_len, &hp, w->rx_backend, w->workers, w->route_count,
                    ka_timeout_s, ka_max, s->reqs++, body_buf, 65536u, resp, 73728u, &ka, &handoff
                );
                if (handoff) {
                    int hfd = s->fd;
                    size_t hfill = msg_len;
                    s->req[msg_len] = saved;
                    size_t hcopy = (s->fill < 65535u) ? s->fill : 65535u;
                    memcpy(handoff_req, s->req, hcopy);
                    handoff_req[hcopy] = '\0';
                    mulk_mux_del_fd(w->mux_fd, hfd);
                    s->fd = -1;
                    mulk_mux_close_slot(w->mux_fd, s, &active);
                    int fl = fcntl(hfd, F_GETFL, 0);
                    if (fl >= 0) (void)fcntl(hfd, F_SETFL, fl & ~O_NONBLOCK);
                    mulk_web_set_sock_timeouts(hfd, w->timeout_ms);
                    MulkWebConn hc = { hfd, NULL, w->timeout_ms };
                    size_t carry_in = hfill;
                    /* Fallback cleanly via handle_client style blocking protocol switch */
                    char meth[16] = {0}, rpath[512] = {0}, rver[32] = "HTTP/1.1";
                    char upg[64] = {0}, acc[128] = {0};
                    mulk_web_parse_req_line(handoff_req, meth, sizeof(meth), rpath, sizeof(rpath), rver, sizeof(rver));
                    char* rqm = strchr(rpath, '?');
                    if (rqm) *rqm = '\0';
                    int is_h2c = mulk_ws_extract_header(handoff_req, "Upgrade", upg, sizeof(upg)) && mulk_ws_find_ci(upg, "h2c") != NULL;
                    int is_ws = mulk_ws_extract_header(handoff_req, "Upgrade", upg, sizeof(upg)) && mulk_ws_find_ci(upg, "websocket") != NULL;
                    int is_sse = mulk_ws_extract_header(handoff_req, "Accept", acc, sizeof(acc)) && mulk_ws_find_ci(acc, "text/event-stream") != NULL;
                    if (is_h2c) {
                        MulkWebRoute* m2 = mulk_web_match_route(meth, rpath);
                        if (m2) mulk_web_exec_route_capture(m2, meth, rpath, body_buf, 65536u);
                        else snprintf(body_buf, 65536u, "{\"h2c\":\"upgraded\"}");
                        static const char H2C_SW2[] = "HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: h2c\r\nAlt-Svc: h3=\":443\"; ma=86400\r\n\r\n";
                        (void)mulk_web_conn_send_all(&hc, H2C_SW2, sizeof(H2C_SW2) - 1u);
                        (void)mulk_web_send_h2_conn(&hc, 1u, body_buf, 0, 1);
                        (void)shutdown(hfd, SHUT_WR);
                        close(hfd);
                    } else if (is_ws) {
                        const char* hs = mulk_ws_handshake_response(handoff_req);
                        (void)mulk_web_conn_send_all(&hc, hs, strlen(hs));
                        if (strstr(hs, "101 ") != NULL) {
                            int64_t ch = mulk_ws_alloc_channel(rpath, hfd, 0);
                            if (ch >= 0) {
                                const char* inc = mulk_ws_recv_text(ch);
                                MulkWebRoute* wr = mulk_web_match_route("WS", rpath);
                                if (wr && wr->handler) wr->handler();
                                char rep[640];
                                if (inc[0]) {
                                    char ep[256], ei[384];
                                    mulk_web_json_escape(rpath, ep, sizeof(ep));
                                    mulk_web_json_escape(inc, ei, sizeof(ei));
                                    snprintf(rep, sizeof(rep), "{\"ws\":\"ok\",\"path\":\"%s\",\"echo\":\"%s\"}", ep, ei);
                                } else snprintf(rep, sizeof(rep), "%s", (wr && wr->body[0]) ? wr->body : "{\"ws\":\"ok\"}");
                                (void)mulk_ws_send_text(ch, rep);
                                (void)mulk_ws_close(ch, 1000);
                                hfd = -1;
                            }
                        }
                        if (hfd >= 0) close(hfd);
                    } else if (is_sse || mulk_web_match_route("SSE", rpath) != NULL) {
                        MulkWebRoute* sr = mulk_web_match_route("SSE", rpath);
                        char lhdr[64]; int64_t sid_since = 0;
                        if (mulk_ws_extract_header(handoff_req, "Last-Event-ID", lhdr, sizeof(lhdr))) sid_since = strtoll(lhdr, NULL, 10);
                        int64_t sid = sr ? sr->sse_stream : -1; int ts = 0;
                        mulk_route_capture_buf[0] = '\0';
                        if (sid < 0) { sid = mulk_sse_stream_open(rpath); ts = 1; if (sid >= 0) (void)mulk_sse_publish(sid, "ready", "{\"stream\":\"live\"}", 2500); }
                        else if (sr && sr->handler) { mulk_route_capture_on = 1; sr->handler(); mulk_route_capture_on = 0; }
                        const char* hdrs = mulk_sse_response_headers("");
                        const char* evs = (mulk_route_capture_buf[0] && (strstr(mulk_route_capture_buf, "id:") || strstr(mulk_route_capture_buf, "event:") || strstr(mulk_route_capture_buf, "data:"))) ? mulk_route_capture_buf : ((sid >= 0) ? mulk_sse_poll_since(sid, sid_since) : "");
                        (void)mulk_web_conn_send_all(&hc, hdrs, strlen(hdrs));
                        if (evs[0]) (void)mulk_web_conn_send_all(&hc, evs, strlen(evs));
                        if (ts && sid >= 0) (void)mulk_sse_stream_close(sid);
                        close(hfd);
                    } else {
                        close(hfd);
                    }
                    (void)carry_in;
                    break;
                }
                s->req[msg_len] = saved;
                if (!ka) {
                    mulk_mux_close_slot(w->mux_fd, s, &active);
                    break;
                }
                if (s->fill > msg_len) {
                    memmove(s->req, s->req + msg_len, s->fill - msg_len);
                    s->fill -= msg_len;
                } else {
                    s->fill = 0;
                }
            }
            if (s->in_use && (closed_peer || eof_flag)) {
                mulk_mux_close_slot(w->mux_fd, s, &active);
            }
        }
        if (active > 0 && w->timeout_ms > 0) {
            for (int i = 0; i < MULK_WORKER_MAX_SLOTS; ++i) {
                if (slots[i].in_use && (now_ms - slots[i].last_ms) > (int64_t)w->timeout_ms) {
                    mulk_mux_close_slot(w->mux_fd, &slots[i], &active);
                }
            }
        }
    }

    for (int i = 0; i < MULK_WORKER_MAX_SLOTS; ++i) {
        if (slots[i].in_use) mulk_mux_close_slot(w->mux_fd, &slots[i], &active);
    }
    free(slots);
    free(body_buf);
    free(resp);
    free(handoff_req);
    return NULL;
}
#endif

static void* mulk_web_worker_main(void* arg) {
    MulkServePool* pool = (MulkServePool*)arg;
#ifdef MULK_NO_HEAP
    char req[8192];
    char body_buf[8192];
    char resp[12288];
    size_t req_cap = sizeof(req), body_cap = sizeof(body_buf), resp_cap = sizeof(resp);
#else
    char* req = (char*)malloc(262144u);
    char* body_buf = (char*)malloc(65536u);
    char* resp = (char*)malloc(73728u);
    size_t req_cap = 262144u, body_cap = 65536u, resp_cap = 73728u;
    if (!req || !body_buf || !resp) {
        free(req); free(body_buf); free(resp);
        return NULL;
    }
#endif
    for (;;) {
        pthread_mutex_lock(&pool->mu);
        while (pool->count == 0 && !pool->shutdown) {
            pthread_cond_wait(&pool->cv, &pool->mu);
        }
        if (pool->count == 0 && pool->shutdown) {
            pthread_mutex_unlock(&pool->mu);
            break;
        }
        int cli = pool->fds[pool->head];
        pool->head = (pool->head + 1) % MULK_WEB_QUEUE_CAP;
        pool->count--;
        pthread_mutex_unlock(&pool->mu);

        mulk_web_set_sock_timeouts(cli, pool->timeout_ms);
        MulkWebConn conn;
        conn.fd = cli;
        conn.tls = NULL;
        conn.timeout_ms = pool->timeout_ms;
#ifdef MULK_TLS_RT_H
        if (pool->tls_ctx) {
            conn.tls = mulk_tls_accept_fd((MulkTlsCtx*)pool->tls_ctx, cli);
            if (!conn.tls) {
                mulk_compat_sock_close(cli);
                continue;
            }
        }
#endif
        mulk_web_handle_client(
            &conn, pool->rx_backend, pool->workers, pool->route_count, pool->timeout_ms,
            req, req_cap, body_buf, body_cap, resp, resp_cap
        );
#ifdef MULK_TLS_RT_H
        if (conn.tls) {
            mulk_tls_close_conn((MulkTlsConn*)conn.tls);
            conn.tls = NULL;
        }
#endif
        if (conn.fd >= 0) mulk_compat_sock_close(conn.fd);
    }
#ifndef MULK_NO_HEAP
    free(req);
    free(body_buf);
    free(resp);
#endif
    return NULL;
}

MULK_WEB_UNUSED static inline int64_t mulk_web_serve_live(int64_t port, int64_t max_conns) {
    atomic_store_explicit(&mulk_web_stop_requested, 0, memory_order_release);
    (void)signal(SIGTERM, mulk_web_on_signal);
    (void)signal(SIGINT, mulk_web_on_signal);
#ifdef SIGPIPE
    (void)signal(SIGPIPE, SIG_IGN);
#endif
    mulk_web_refresh_log_flag();
    int64_t srv = mulk_ws_listen_local(port);
    if (srv < 0) return -1;
    (void)mulk_compat_sock_set_nonblock((int)srv, 1);
    int64_t actual_port = mulk_ws_bound_port(srv);
    const char* rx_backend = mulk_web_reactor_backend();
    const char* bind_host = getenv("MULK_HTTP_HOST");
    if (!bind_host || !bind_host[0]) bind_host = "127.0.0.1";

    int workers = 4;
    const char* w_env = getenv("MULK_HTTP_WORKERS");
    if (w_env && w_env[0]) {
        int wv = atoi(w_env);
        if (wv >= 1 && wv <= 64) workers = wv;
    } else if (max_conns == 1) {
        workers = 1;
    }

    int timeout_ms = 5000;
    const char* t_env = getenv("MULK_HTTP_TIMEOUT_MS");
    if (t_env && t_env[0]) {
        int tv = atoi(t_env);
        if (tv >= 50 && tv <= 300000) timeout_ms = tv;
    }

    void* tls_ctx = NULL;
    int tls_enabled = 0;
#ifdef MULK_TLS_RT_H
    const char* tls_cert = getenv("MULK_TLS_CERT");
    const char* tls_key = getenv("MULK_TLS_KEY");
    if (tls_cert && tls_cert[0] && tls_key && tls_key[0]) {
        tls_ctx = mulk_tls_server_ctx_new(tls_cert, tls_key);
        if (!tls_ctx) {
            mulk_ws_close_listener(srv);
            (void)mulk_web_reactor_close();
            return -1;
        }
        tls_enabled = 1;
    }
#endif

    printf(
        "MULK_SERVE_READY port=%lld bind=%s reactor=%s workers=%d tls=%d\n",
        (long long)actual_port, bind_host, rx_backend, workers, tls_enabled
    );
    fflush(stdout);

    int route_cnt = mulk_web_count_routes();
    int64_t handled = 0;

#if defined(__APPLE__) || defined(__FreeBSD__) || defined(__linux__)
    int use_mux = (tls_ctx == NULL);
    if (use_mux) {
        MulkMuxWorker* mws = (MulkMuxWorker*)calloc((size_t)workers, sizeof(MulkMuxWorker));
        pthread_t tids[64];
        int spawned = 0;
        for (int i = 0; i < workers; ++i) {
            memset(&mws[i], 0, sizeof(MulkMuxWorker));
#if defined(__APPLE__) || defined(__FreeBSD__)
            mws[i].mux_fd = kqueue();
#elif defined(__linux__)
            mws[i].mux_fd = epoll_create1(EPOLL_CLOEXEC);
#else
            mws[i].mux_fd = -1;
#endif
            mws[i].wake[0] = -1; mws[i].wake[1] = -1;
            if (mws[i].mux_fd < 0 || pipe(mws[i].wake) != 0) {
                use_mux = 0;
                break;
            }
            int f0 = fcntl(mws[i].wake[0], F_GETFL, 0); if (f0 >= 0) (void)fcntl(mws[i].wake[0], F_SETFL, f0 | O_NONBLOCK);
            int f1 = fcntl(mws[i].wake[1], F_GETFL, 0); if (f1 >= 0) (void)fcntl(mws[i].wake[1], F_SETFL, f1 | O_NONBLOCK);
            pthread_mutex_init(&mws[i].mu, NULL);
            atomic_init(&mws[i].wake_pending, 0);
            mws[i].rx_backend = rx_backend;
            mws[i].workers = workers;
            mws[i].route_count = route_cnt;
            mws[i].timeout_ms = timeout_ms;
            mws[i].drain_active = (max_conns > 0) ? 1 : 0;
            if (pthread_create(&tids[i], NULL, mulk_web_mux_worker_main, &mws[i]) == 0) spawned++;
        }
        if (use_mux && spawned == workers) {
            int rr = 0;
            while (!atomic_load_explicit(&mulk_web_stop_requested, memory_order_acquire) &&
                   (max_conns <= 0 || handled < max_conns)) {
                int pr = mulk_reactor_wait_fd(mulk_web_reactor_handle, (int)srv, 100);
                if (atomic_load_explicit(&mulk_web_stop_requested, memory_order_acquire)) break;
                if (pr <= 0) continue;
                int batch_fds[64][64];
                int batch_cnt[64] = {0};
                int total_batch = 0;
                while ((max_conns <= 0 || handled < max_conns) && total_batch < 256) {
                    int wi = rr % spawned;
                    if (batch_cnt[wi] >= 64) break;
                    int cli = accept((int)srv, NULL, NULL);
                    if (cli < 0) break;
                    int yes = 1;
                    (void)setsockopt(cli, IPPROTO_TCP, TCP_NODELAY, &yes, sizeof(yes));
                    int cfl = fcntl(cli, F_GETFL, 0);
                    if (cfl >= 0) (void)fcntl(cli, F_SETFL, cfl | O_NONBLOCK);
                    rr++;
                    batch_fds[wi][batch_cnt[wi]++] = cli;
                    total_batch++;
                    handled++;
                }
                for (int wi = 0; wi < spawned; ++wi) {
                    int n = batch_cnt[wi];
                    if (n == 0) continue;
                    MulkMuxWorker* tw = &mws[wi];
                    pthread_mutex_lock(&tw->mu);
                    for (int k = 0; k < n; ++k) {
                        if (tw->pcount >= 512) {
                            close(batch_fds[wi][k]);
                        } else {
                            tw->pending[tw->ptail] = batch_fds[wi][k];
                            tw->ptail = (tw->ptail + 1) % 512;
                            tw->pcount++;
                        }
                    }
                    pthread_mutex_unlock(&tw->mu);
                    if (atomic_exchange_explicit(&tw->wake_pending, 1, memory_order_acq_rel) == 0) {
                        char b = 1; (void)write(tw->wake[1], &b, 1);
                    }
                }
            }
            for (int i = 0; i < spawned; ++i) {
                pthread_mutex_lock(&mws[i].mu);
                mws[i].shutdown = 1;
                pthread_mutex_unlock(&mws[i].mu);
                char b = 1; (void)write(mws[i].wake[1], &b, 1);
            }
            for (int i = 0; i < spawned; ++i) pthread_join(tids[i], NULL);
            for (int i = 0; i < workers; ++i) {
                pthread_mutex_destroy(&mws[i].mu);
                if (mws[i].wake[0] >= 0) close(mws[i].wake[0]);
                if (mws[i].wake[1] >= 0) close(mws[i].wake[1]);
                if (mws[i].mux_fd >= 0) close(mws[i].mux_fd);
            }
            free(mws);
#ifdef MULK_TLS_RT_H
            if (tls_ctx) mulk_tls_ctx_free((MulkTlsCtx*)tls_ctx);
#endif
            mulk_ws_close_listener(srv);
            (void)mulk_web_reactor_close();
            return handled;
        }
        for (int i = 0; i < spawned; ++i) {
            pthread_mutex_lock(&mws[i].mu); mws[i].shutdown = 1; pthread_mutex_unlock(&mws[i].mu);
            if (mws[i].wake[1] >= 0) { char b = 1; (void)write(mws[i].wake[1], &b, 1); }
            pthread_join(tids[i], NULL);
        }
        for (int i = 0; i < workers; ++i) {
            if (mws[i].wake[0] >= 0) close(mws[i].wake[0]);
            if (mws[i].wake[1] >= 0) close(mws[i].wake[1]);
            if (mws[i].mux_fd >= 0) close(mws[i].mux_fd);
        }
        free(mws);
    }
#endif

    (void)mulk_compat_sock_set_nonblock((int)srv, 0);
    MulkServePool pool;
    memset(&pool, 0, sizeof(pool));
    pthread_mutex_init(&pool.mu, NULL);
    pthread_cond_init(&pool.cv, NULL);
    pool.rx_backend = rx_backend;
    pool.workers = workers;
    pool.route_count = route_cnt;
    pool.timeout_ms = timeout_ms;
    pool.tls_ctx = tls_ctx;

    pthread_t tids[64];
    int spawned = 0;
    for (int i = 0; i < workers; ++i) {
        if (pthread_create(&tids[i], NULL, mulk_web_worker_main, &pool) == 0) spawned++;
    }

    while (!atomic_load_explicit(&mulk_web_stop_requested, memory_order_acquire) &&
           (max_conns <= 0 || handled < max_conns)) {
        int pr = mulk_reactor_wait_fd(mulk_web_reactor_handle, (int)srv, 100);
        if (atomic_load_explicit(&mulk_web_stop_requested, memory_order_acquire)) break;
        if (pr <= 0) {
            if (max_conns > 0 && handled >= max_conns) break;
            continue;
        }
        int cli = mulk_compat_sock_accept((int)srv, NULL, NULL);
        if (cli < 0) continue;

        pthread_mutex_lock(&pool.mu);
        if (pool.count >= MULK_WEB_QUEUE_CAP) {
            pthread_mutex_unlock(&pool.mu);
            static const char BUSY[] =
                "HTTP/1.1 503 Service Unavailable\r\n"
                "Connection: close\r\n"
                "Retry-After: 1\r\n"
                "\r\n{\"error\":\"server_busy\"}";
            (void)mulk_compat_sock_send(cli, BUSY, sizeof(BUSY) - 1u, 0);
            mulk_compat_sock_close(cli);
            handled++;
            continue;
        }
        pool.fds[pool.tail] = cli;
        pool.tail = (pool.tail + 1) % MULK_WEB_QUEUE_CAP;
        pool.count++;
        pthread_cond_signal(&pool.cv);
        pthread_mutex_unlock(&pool.mu);
        handled++;
    }

    pthread_mutex_lock(&pool.mu);
    pool.shutdown = 1;
    pthread_cond_broadcast(&pool.cv);
    pthread_mutex_unlock(&pool.mu);
    for (int i = 0; i < spawned; ++i) {
        pthread_join(tids[i], NULL);
    }
    pthread_cond_destroy(&pool.cv);
    pthread_mutex_destroy(&pool.mu);

#ifdef MULK_TLS_RT_H
    if (tls_ctx) mulk_tls_ctx_free((MulkTlsCtx*)tls_ctx);
#endif
    mulk_ws_close_listener(srv);
    (void)mulk_web_reactor_close();
    return handled;
}

#endif
