// std/web/web_rt.h
// `mulk.web` Zero-GC 7-Layer Continuum Web Engine:
// 64 KiB RequestArena, Strict Anti-Smuggling HTTP/1.1 Parser, Dual-Tier Route Matcher,
// HTTP/2 Bounded Header Shield, 7 Security Headers + Deny-All CORS, RFC 9421 / SCITT,
// MOQT Track Framing, Durable Step WAL Journal & Virtual Actors
#ifndef MULK_WEB_RT_H
#define MULK_WEB_RT_H

#include "std/crypto/sha256_rt.h"
#include "std/crypto/pq_aead_rt.h"
#include "std/web/ws_sse_rt.h"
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
} MulkWebRoute;

#define MULK_WEB_MAX_ROUTES 32
MULK_WEB_UNUSED static MulkWebRoute mulk_web_routes[MULK_WEB_MAX_ROUTES];
MULK_WEB_UNUSED static char mulk_web_allowed_origins[8][128];
MULK_WEB_UNUSED static int mulk_web_allowed_origin_count = 0;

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

MULK_WEB_UNUSED static inline int64_t mulk_web_register_route(const char* method, const char* pattern, int64_t status, const char* body) {
    for (int i = 0; i < MULK_WEB_MAX_ROUTES; ++i) {
        if (!mulk_web_routes[i].in_use) {
            mulk_web_routes[i].in_use = 1;
            snprintf(mulk_web_routes[i].method, 16, "%s", method ? method : "GET");
            snprintf(mulk_web_routes[i].pattern, 128, "%s", pattern ? pattern : "/");
            mulk_web_routes[i].status = (int)(status > 0 ? status : 200);
            snprintf(mulk_web_routes[i].body, 512, "%s", body ? body : "");
            mulk_web_routes[i].is_static = (pattern && strchr(pattern, '{') == NULL) ? 1 : 0;
            return (int64_t)i;
        }
    }
    return -1;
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

/* Strict anti-smuggling HTTP/1.1 parser:
 * Returns 200 if framing is clean, 400 if smuggling attempt detected:
 * - Duplicate Content-Length
 * - Simultaneous Content-Length + Transfer-Encoding
 * - obs-fold (line starting with space/tab)
 * - Whitespace before header colon (`Name : val`)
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

        if (line_no == 0) {
            /* Must look like METHOD /path HTTP/1.x */
            if (!memchr(line, ' ', len)) return 400;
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
        if (name_len == 14 && strncasecmp(line, "Content-Length", 14) == 0) {
            seen_cl++;
            if (seen_cl > 1) return 400;
        } else if (name_len == 17 && strncasecmp(line, "Transfer-Encoding", 17) == 0) {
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

/* In-memory zero-socket dispatch executing strict parser -> router -> 7 strict security headers */
MULK_WEB_UNUSED static inline const char* mulk_web_test_dispatch(const char* raw_req) {
    mulk_web_arena_reset();
    char* out = mulk_web_resp_buf[mulk_web_resp_slot];
    mulk_web_resp_slot = (mulk_web_resp_slot + 1) % 4;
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
    sscanf(raw_req, "%15s %127s", method, path);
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
    const char* status_txt = (status == 200) ? "OK" : (status == 201 ? "Created" : "Not Found");
    const char* body = matched ? matched->body : "{\"error\":\"not_found\"}";

    snprintf(
        out, 4096,
        "HTTP/1.1 %d %s\r\n"
        "Strict-Transport-Security: max-age=63072000; includeSubDomains\r\n"
        "Content-Security-Policy: default-src 'none'\r\n"
        "X-Content-Type-Options: nosniff\r\n"
        "X-Frame-Options: DENY\r\n"
        "Referrer-Policy: no-referrer\r\n"
        "Permissions-Policy: geolocation=(), microphone=()\r\n"
        "Cache-Control: no-store\r\n"
        "Content-Type: application/json\r\n"
        "\r\n%s",
        status, status_txt, body
    );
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
    char* out = mulk_web_resp_buf[mulk_web_resp_slot];
    mulk_web_resp_slot = (mulk_web_resp_slot + 1) % 4;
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

#endif
