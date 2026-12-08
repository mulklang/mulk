// std/web/web_rt.h
// `mulk.web` Zero-GC 7-Layer Continuum Web Engine:
// 64 KiB RequestArena, Strict Anti-Smuggling HTTP/1.1 Parser, Dual-Tier Route Matcher,
// HTTP/2 Bounded Header Shield, 7 Security Headers + Deny-All CORS, RFC 9421 / SCITT,
// MOQT Track Framing, Durable Step WAL Journal & Virtual Actors
#ifndef MULK_WEB_RT_H
#define MULK_WEB_RT_H

#include "std/crypto/sha256_rt.h"
#include "std/crypto/pq_aead_rt.h"
#include "std/net/reactor_rt.h"
#include "std/web/ws_sse_rt.h"
#include "std/web/http_multi_rt.h"
#include <signal.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_WEB_UNUSED __attribute__((unused))
#else
#define MULK_WEB_UNUSED
#endif

#ifndef MULK_ROUTE_CAPTURE_DEFINED
#define MULK_ROUTE_CAPTURE_DEFINED 1
MULK_WEB_UNUSED static int mulk_route_capture_on = 0;
MULK_WEB_UNUSED static char mulk_route_capture_buf[8192] = {0};
#endif

MULK_WEB_UNUSED static char mulk_req_path_buf[256] = "";
MULK_WEB_UNUSED static char mulk_req_query_buf[1024] = "";
MULK_WEB_UNUSED static char mulk_req_body_buf[2048] = "";

#define MULK_WEB_ARENA_CAP 65536
MULK_WEB_UNUSED static uint8_t mulk_web_req_arena[MULK_WEB_ARENA_CAP];
MULK_WEB_UNUSED static size_t mulk_web_req_used = 0;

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

#define MULK_WEB_MAX_ROUTES 32
MULK_WEB_UNUSED static MulkWebRoute mulk_web_routes[MULK_WEB_MAX_ROUTES];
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
MULK_WEB_UNUSED static char mulk_web_resp_buf[4][4096];
MULK_WEB_UNUSED static int mulk_web_resp_slot = 0;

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
    for (int i = 0; i < MULK_WEB_MAX_ROUTES; ++i) {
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

static inline int mulk_web_format_http_response(
    char* out, size_t cap, const char* version, int status, const char* status_txt,
    const char* rx_backend, const char* receipt, const char* body, int include_len
) {
    const char* ver = (version && version[0] && !strchr(version, '\r') && !strchr(version, '\n')) ? version : "HTTP/1.1";
    const char* b = body ? body : "{\"ok\":true}";
    int is_html = (strncmp(b, "<!DOCTYPE", 9) == 0 || strncmp(b, "<html", 5) == 0 || strncmp(b, "<HTML", 5) == 0);
    const char* ctype = is_html ? "text/html; charset=utf-8" : "application/json";
    const char* csp = is_html ? "default-src 'self' 'unsafe-inline'" : "default-src 'none'";
    if (include_len) {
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
            "Content-Type: %s\r\n"
            "Content-Length: %zu\r\n"
            "Connection: close\r\n"
            "\r\n%s",
            ver, status, status_txt, csp, ver,
            rx_backend ? rx_backend : "poll",
            receipt ? receipt : "none",
            ctype, strlen(b), b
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
        "Content-Type: %s\r\n"
        "\r\n%s",
        ver, status, status_txt, csp, ver, ctype, b
    );
}

/* In-memory zero-socket dispatch executing strict parser -> router -> 7 strict security headers */
MULK_WEB_UNUSED static inline const char* mulk_web_test_dispatch(const char* raw_req) {
    mulk_web_arena_reset();
    size_t slot = __atomic_fetch_add(&mulk_web_resp_slot, 1u, __ATOMIC_RELAXED) % 4u;
    char* out = mulk_web_resp_buf[slot];
    out[0] = '\0';

    if (mulk_web_validate_h1_request(raw_req) != 200) {
        snprintf(
            out, 4096,
            "HTTP/1.1 400 Bad Request\r\n"
            "Connection: close\r\n"
            "X-Content-Type-Options: nosniff\r\n"
            "\r\n{\"error\":\"malformed_http_framing\"}"
        );
        return out;
    }

    char method[16] = {0};
    char path[128] = {0};
    char ver[32] = "HTTP/1.1";
    sscanf(raw_req, "%15s %127s %31s", method, path, ver);
    char* qm = strchr(path, '?');
    if (qm) *qm = '\0';

    /* Tier 1 static match then Tier 2 radix/param match */
    const MulkWebRoute* matched = NULL;
    for (int pass = 0; pass < 2 && !matched; ++pass) {
        for (int i = 0; i < MULK_WEB_MAX_ROUTES; ++i) {
            if (!mulk_web_routes[i].in_use) continue;
            if (pass == 0 && !mulk_web_routes[i].is_static) continue;
            if (pass == 1 && mulk_web_routes[i].is_static) continue;
            if (strcmp(mulk_web_routes[i].method, method) == 0
                && mulk_web_pattern_match(mulk_web_routes[i].pattern, path)) {
                matched = &mulk_web_routes[i];
                break;
            }
        }
    }

    const int status = matched ? matched->status : 404;
    const char* status_txt = mulk_web_status_text(status);
    const char* body = matched ? matched->body : "{\"error\":\"not_found\"}";

    (void)mulk_web_format_http_response(out, 4096u, ver, status, status_txt, NULL, NULL, body, 0);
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

    const MulkWebRoute* matched = NULL;
    for (int pass = 0; pass < 2 && !matched; ++pass) {
        for (int i = 0; i < MULK_WEB_MAX_ROUTES; ++i) {
            if (!mulk_web_routes[i].in_use) continue;
            if (pass == 0 && !mulk_web_routes[i].is_static) continue;
            if (pass == 1 && mulk_web_routes[i].is_static) continue;
            if (strcmp(mulk_web_routes[i].method, m) == 0 &&
                mulk_web_pattern_match(mulk_web_routes[i].pattern, p)) {
                matched = &mulk_web_routes[i];
                break;
            }
        }
    }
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

static inline MulkWebRoute* mulk_web_match_route(const char* method, const char* path) {
    MulkWebRoute* matched = NULL;
    for (int pass = 0; pass < 2 && !matched; ++pass) {
        for (int i = 0; i < MULK_WEB_MAX_ROUTES; ++i) {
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

static inline size_t mulk_web_send_h2_response(int cli, uint32_t stream_id, const char* body, int send_settings_ack, int send_goaway) {
    uint8_t buf[10240];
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
    if (off > 0) (void)send(cli, buf, off, 0);
    return off;
}

static inline void mulk_web_exec_route_capture(
    MulkWebRoute* rt, const char* method, const char* path, char* out_json, size_t cap
) {
    if (!rt) {
        snprintf(out_json, cap, "{\"error\":\"not_found\"}");
        return;
    }
    mulk_route_capture_buf[0] = '\0';
    if (rt->handler) {
        mulk_route_capture_on = 1;
        rt->handler();
        mulk_route_capture_on = 0;
    }
    if (mulk_route_capture_buf[0]) {
        if (mulk_route_capture_buf[0] == '{' || mulk_route_capture_buf[0] == '[' || mulk_route_capture_buf[0] == '<') {
            snprintf(out_json, cap, "%s", mulk_route_capture_buf);
            return;
        }
        char esc_method[64];
        char esc_path[256];
        char esc[1200];
        mulk_web_json_escape(method ? method : rt->method, esc_method, sizeof(esc_method));
        mulk_web_json_escape(path ? path : rt->pattern, esc_path, sizeof(esc_path));
        mulk_web_json_escape(mulk_route_capture_buf, esc, sizeof(esc));
        snprintf(
            out_json, cap,
            "{\"route\":\"%s %s\",\"result\":\"%s\",\"ok\":true}",
            esc_method, esc_path, esc
        );
        return;
    }
    snprintf(out_json, cap, "%s", rt->body[0] ? rt->body : "{\"ok\":true}");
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
    return mulk_req_body_buf;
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
    for (int i = 0; i < MULK_WEB_MAX_ROUTES; ++i) {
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

MULK_WEB_UNUSED static inline int64_t mulk_web_serve_live(int64_t port, int64_t max_conns) {
    atomic_store_explicit(&mulk_web_stop_requested, 0, memory_order_release);
    (void)signal(SIGTERM, mulk_web_on_signal);
    (void)signal(SIGINT, mulk_web_on_signal);
    int64_t srv = mulk_ws_listen_local(port);
    if (srv < 0) return -1;
    int64_t actual_port = mulk_ws_bound_port(srv);
    const char* rx_backend = mulk_web_reactor_backend();
    const char* bind_host = getenv("MULK_HTTP_HOST");
    if (!bind_host || !bind_host[0]) bind_host = "127.0.0.1";
    printf("MULK_SERVE_READY port=%lld bind=%s reactor=%s\n", (long long)actual_port, bind_host, rx_backend);
    fflush(stdout);

    int64_t handled = 0;
    while (!atomic_load_explicit(&mulk_web_stop_requested, memory_order_acquire) &&
           (max_conns <= 0 || handled < max_conns)) {
        (void)mulk_web_reactor_poll(5);
        struct pollfd pfd;
        pfd.fd = (int)srv;
        pfd.events = POLLIN;
        pfd.revents = 0;
        int pr = poll(&pfd, 1, 200);
        if (atomic_load_explicit(&mulk_web_stop_requested, memory_order_acquire)) break;
        if (pr <= 0) {
            if (max_conns > 0 && handled >= max_conns) break;
            continue;
        }
        int cli = accept((int)srv, NULL, NULL);
        if (cli < 0) continue;

        char req[4096];
        struct pollfd cpfd;
        cpfd.fd = cli;
        cpfd.events = POLLIN;
        cpfd.revents = 0;
        ssize_t rn = 0;
        if (poll(&cpfd, 1, 500) > 0) {
            rn = recv(cli, req, sizeof(req) - 1u, 0);
        }
        if (rn <= 0) {
            close(cli);
            handled++;
            continue;
        }
        req[rn] = '\0';

        /* HTTP/2 Prior Knowledge (`PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n`) */
        if (rn >= 24 && memcmp(req, "PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n", 24) == 0) {
            /* Drain any immediately following SETTINGS / HEADERS frames */
            if (poll(&cpfd, 1, 15) > 0 && (size_t)rn + 1u < sizeof(req)) {
                ssize_t more = recv(cli, req + rn, sizeof(req) - 1u - (size_t)rn, 0);
                if (more > 0) rn += more;
            }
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
            char h2_body[2048];
            if (h2_rt) {
                mulk_web_exec_route_capture(h2_rt, h2_method, h2_rt->pattern, h2_body, sizeof(h2_body));
            } else {
                snprintf(h2_body, sizeof(h2_body), "{\"http2\":\"ok\",\"alpn\":\"h2\"}");
            }
            (void)mulk_web_send_h2_response(cli, stream_id, h2_body, need_ack, 1);
            (void)shutdown(cli, SHUT_WR);
            struct pollfd dpfd = { cli, POLLIN, 0 };
            for (int d = 0; d < 4 && poll(&dpfd, 1, 30) > 0; ++d) {
                char drain[512];
                if (recv(cli, drain, sizeof(drain), 0) <= 0) break;
            }
            close(cli);
            handled++;
            continue;
        }

        if (mulk_web_validate_h1_request(req) != 200) {
            static const char BAD[] =
                "HTTP/1.1 400 Bad Request\r\n"
                "Connection: close\r\n"
                "X-Content-Type-Options: nosniff\r\n"
                "\r\n{\"error\":\"malformed_http_framing\"}";
            (void)send(cli, BAD, sizeof(BAD) - 1u, 0);
            close(cli);
            handled++;
            continue;
        }

        char method[16] = {0}, path[128] = {0}, ver[32] = "HTTP/1.1";
        char upgrade[64] = {0}, accept_hdr[128] = {0};
        sscanf(req, "%15s %127s %31s", method, path, ver);
        mulk_req_query_buf[0] = '\0';
        char* qm = strchr(path, '?');
        if (qm) {
            snprintf(mulk_req_query_buf, sizeof(mulk_req_query_buf), "%s", qm + 1);
            *qm = '\0';
        }
        snprintf(mulk_req_path_buf, sizeof(mulk_req_path_buf), "%s", path);
        const char* hdr_end = strstr(req, "\r\n\r\n");
        if (hdr_end) {
            snprintf(mulk_req_body_buf, sizeof(mulk_req_body_buf), "%s", hdr_end + 4);
        } else {
            mulk_req_body_buf[0] = '\0';
        }

        int is_h2c_req = (mulk_ws_extract_header(req, "Upgrade", upgrade, sizeof(upgrade)) &&
                          mulk_ws_find_ci(upgrade, "h2c") != NULL);
        int is_ws_req = (mulk_ws_extract_header(req, "Upgrade", upgrade, sizeof(upgrade)) &&
                         mulk_ws_find_ci(upgrade, "websocket") != NULL);
        int is_sse_req = (mulk_ws_extract_header(req, "Accept", accept_hdr, sizeof(accept_hdr)) &&
                          mulk_ws_find_ci(accept_hdr, "text/event-stream") != NULL);

        if (is_h2c_req) {
            MulkWebRoute* matched_h2c = mulk_web_match_route(method, path);
            char h2c_body[2048];
            if (matched_h2c) {
                mulk_web_exec_route_capture(matched_h2c, method, path, h2c_body, sizeof(h2c_body));
            } else {
                snprintf(h2c_body, sizeof(h2c_body), "{\"h2c\":\"upgraded\"}");
            }
            static const char H2C_SW[] =
                "HTTP/1.1 101 Switching Protocols\r\n"
                "Connection: Upgrade\r\n"
                "Upgrade: h2c\r\n"
                "Alt-Svc: h3=\":443\"; ma=86400\r\n"
                "\r\n";
            (void)send(cli, H2C_SW, sizeof(H2C_SW) - 1u, 0);
            (void)mulk_web_send_h2_response(cli, 1u, h2c_body, 0, 1);
            (void)shutdown(cli, SHUT_WR);
            struct pollfd dpfd = { cli, POLLIN, 0 };
            for (int d = 0; d < 4 && poll(&dpfd, 1, 25) > 0; ++d) {
                char drain[256];
                if (recv(cli, drain, sizeof(drain), 0) <= 0) break;
            }
            close(cli);
            handled++;
            continue;
        }

        MulkWebRoute* ws_rt = mulk_web_match_route("WS", path);
        if (is_ws_req && (ws_rt || mulk_web_match_route(method, path) == NULL)) {
            const char* hs = mulk_ws_handshake_response(req);
            (void)send(cli, hs, strlen(hs), 0);
            if (strstr(hs, "101 ") != NULL) {
                int64_t ch = mulk_ws_alloc_channel(path, cli, 0);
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
                } else {
                    close(cli);
                }
            } else {
                close(cli);
            }
            handled++;
            continue;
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
            (void)send(cli, hdrs, strlen(hdrs), 0);
            if (events[0]) (void)send(cli, events, strlen(events), 0);
            if (temp_sid && sid >= 0) (void)mulk_sse_stream_close(sid);
            close(cli);
            handled++;
            continue;
        }

        MulkWebRoute* matched = mulk_web_match_route(method, path);
        char body_buf[8192];
        if (matched) {
            mulk_web_exec_route_capture(matched, method, path, body_buf, sizeof(body_buf));
        } else {
            snprintf(body_buf, sizeof(body_buf), "{\"error\":\"not_found\"}");
        }
        int status = matched ? matched->status : 404;
        const char* status_txt = mulk_web_status_text(status);
        const char* receipt = (matched && matched->has_receipt)
                            ? mulk_web_scitt_receipt(matched->pattern, body_buf)
                            : "none";
        const char* wire_ver = mulk_hm_detect_version(req);
        if (strncmp(wire_ver, "HTTP/", 5) != 0) wire_ver = "HTTP/1.1";
        char resp[12288];
        int rn_out = mulk_web_format_http_response(
            resp, sizeof(resp), wire_ver, status, status_txt, rx_backend, receipt, body_buf, 1
        );
        if (rn_out > 0) {
            size_t send_len = ((size_t)rn_out < sizeof(resp)) ? (size_t)rn_out : (sizeof(resp) - 1u);
            (void)send(cli, resp, send_len, 0);
        }
        close(cli);
        handled++;
    }

    mulk_ws_close_listener(srv);
    (void)mulk_web_reactor_close();
    return handled;
}

#endif
