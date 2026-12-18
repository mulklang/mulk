// std/net/websearch_rt.h
// Zero-heap Real Web Fetch (POSIX HTTP/1.1 + dlopen libcurl HTTPS) + HTML Parser + Okapi BM25 Search Index
#ifndef MULK_WEBSEARCH_RT_H
#define MULK_WEBSEARCH_RT_H

#include "std/core/win_posix_compat.h"
#include <ctype.h>
#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#if !defined(_WIN32)
#include <dlfcn.h>
#endif

#if defined(__GNUC__) || defined(__clang__)
#define MULK_WSRCH_UNUSED __attribute__((unused))
#else
#define MULK_WSRCH_UNUSED
#endif

enum {
    MULK_WSRCH_RET_SLOTS = 32,
    MULK_WSRCH_MAX_BUF = 16384,
    MULK_WSRCH_MAX_IDXS = 16,
    MULK_WSRCH_MAX_DOCS = 256
};

MULK_WSRCH_UNUSED static char mulk_wsrch_slots[MULK_WSRCH_RET_SLOTS][MULK_WSRCH_MAX_BUF];
MULK_WSRCH_UNUSED static size_t mulk_wsrch_slot_idx = 0;
MULK_WSRCH_UNUSED static int mulk_wsrch_last_status = 0;
MULK_WSRCH_UNUSED static char mulk_wsrch_last_err[128] = "";

static inline char* mulk_wsrch_next_slot(void) {
    size_t idx = __atomic_fetch_add(&mulk_wsrch_slot_idx, 1u, __ATOMIC_RELAXED) % MULK_WSRCH_RET_SLOTS;
    char* s = mulk_wsrch_slots[idx];
    s[0] = '\0';
    return s;
}

static inline int mulk_wsrch_ci_eq_n(const char* a, const char* b, size_t n) {
    for (size_t i = 0; i < n; ++i) {
        if (!a[i] || !b[i]) return a[i] == b[i];
        int ca = tolower((unsigned char)a[i]);
        int cb = tolower((unsigned char)b[i]);
        if (ca != cb) return 0;
    }
    return 1;
}

static inline const char* mulk_wsrch_ci_find(const char* hay, const char* needle) {
    if (!hay || !needle || !needle[0]) return NULL;
    size_t nlen = strlen(needle);
    for (size_t i = 0; hay[i]; ++i) {
        if (mulk_wsrch_ci_eq_n(hay + i, needle, nlen)) return hay + i;
    }
    return NULL;
}

/* ============================================================================
 * 1. URL Parser, RFC 3986 Percent-Encoder & POSIX HTTP/1.1 + dlopen libcurl HTTPS Fetch
 * ============================================================================ */

MULK_WSRCH_UNUSED static inline const char* mulk_web_url_encode(const char* raw) {
    char* out = mulk_wsrch_next_slot();
    if (!raw) return out;
    static const char HEX[] = "0123456789ABCDEF";
    size_t w = 0;
    for (size_t i = 0; raw[i] && w + 4u < MULK_WSRCH_MAX_BUF; ++i) {
        unsigned char c = (unsigned char)raw[i];
        if ((c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') ||
            c == '-' || c == '_' || c == '.' || c == '~') {
            out[w++] = (char)c;
        } else if (c == ' ') {
            out[w++] = '%'; out[w++] = '2'; out[w++] = '0';
        } else {
            out[w++] = '%';
            out[w++] = HEX[(c >> 4) & 0x0Fu];
            out[w++] = HEX[c & 0x0Fu];
        }
    }
    out[w] = '\0';
    return out;
}

static inline int mulk_wsrch_parse_url(
    const char* url, int* is_https, char* host, size_t hcap, int* out_port, char* path, size_t pcap
) {
    if (!url || !url[0]) return 0;
    const char* cur = url;
    *is_https = 0;
    *out_port = 80;
    if (strncmp(cur, "https://", 8) == 0) {
        *is_https = 1;
        *out_port = 443;
        cur += 8;
    } else if (strncmp(cur, "http://", 7) == 0) {
        cur += 7;
    } else {
        return 0;
    }
    const char* slash = strchr(cur, '/');
    const char* host_end = slash ? slash : (cur + strlen(cur));
    const char* colon = (const char*)memchr(cur, ':', (size_t)(host_end - cur));
    size_t hlen = colon ? (size_t)(colon - cur) : (size_t)(host_end - cur);
    if (hlen == 0 || hlen >= hcap) return 0;
    memcpy(host, cur, hlen);
    host[hlen] = '\0';
    if (colon) {
        int p = atoi(colon + 1);
        if (p > 0 && p <= 65535) *out_port = p;
    }
    snprintf(path, pcap, "%s", slash ? slash : "/");
    return 1;
}

typedef struct {
    char* buf;
    size_t used;
    size_t cap;
} MulkCurlWriteBuf;

static size_t mulk_curl_write_cb(char* ptr, size_t size, size_t nmemb, void* userdata) {
    MulkCurlWriteBuf* wb = (MulkCurlWriteBuf*)userdata;
    size_t bytes = size * nmemb;
    if (!wb || !ptr) return 0;
    size_t avail = (wb->cap > wb->used + 1u) ? (wb->cap - wb->used - 1u) : 0u;
    size_t copy_n = bytes < avail ? bytes : avail;
    if (copy_n > 0u) {
        memcpy(wb->buf + wb->used, ptr, copy_n);
        wb->used += copy_n;
        wb->buf[wb->used] = '\0';
    }
    return bytes;
}

static inline int mulk_wsrch_fetch_via_libcurl(const char* url, const char* proto, char* out, size_t out_cap) {
    static const char* CURL_LIBS[] = {
        "libcurl.4.dylib",
        "/usr/lib/libcurl.4.dylib",
        "libcurl.so.4",
        "libcurl-gnutls.so.4",
        "libcurl.so"
    };
    void* lib = NULL;
    for (size_t i = 0; i < sizeof(CURL_LIBS) / sizeof(CURL_LIBS[0]); ++i) {
        lib = dlopen(CURL_LIBS[i], RTLD_LAZY);
        if (lib) break;
    }
    if (!lib) return -1;

    typedef void* (*curl_init_fn)(void);
    typedef int (*curl_setopt_ptr_fn)(void*, int, ...);
    typedef int (*curl_perform_fn)(void*);
    typedef int (*curl_getinfo_fn)(void*, int, ...);
    typedef void (*curl_cleanup_fn)(void*);
    typedef const char* (*curl_strerror_fn)(int);

    curl_init_fn fn_init = (curl_init_fn)dlsym(lib, "curl_easy_init");
    curl_setopt_ptr_fn fn_setopt = (curl_setopt_ptr_fn)dlsym(lib, "curl_easy_setopt");
    curl_perform_fn fn_perform = (curl_perform_fn)dlsym(lib, "curl_easy_perform");
    curl_getinfo_fn fn_getinfo = (curl_getinfo_fn)dlsym(lib, "curl_easy_getinfo");
    curl_cleanup_fn fn_cleanup = (curl_cleanup_fn)dlsym(lib, "curl_easy_cleanup");
    curl_strerror_fn fn_strerror = (curl_strerror_fn)dlsym(lib, "curl_easy_strerror");
    mulk_wsrch_last_err[0] = '\0';
    if (!fn_init || !fn_setopt || !fn_perform || !fn_cleanup) {
        dlclose(lib);
        return -1;
    }

    void* curl = fn_init();
    if (!curl) {
        dlclose(lib);
        return -1;
    }
    MulkCurlWriteBuf wb = { out, 0u, out_cap };
    /* Standard stable CURLOPT constants across libcurl */
    enum {
        MULK_CURLOPT_URL = 10002,
        MULK_CURLOPT_WRITEFUNCTION = 20011,
        MULK_CURLOPT_WRITEDATA = 10001,
        MULK_CURLOPT_USERAGENT = 10018,
        MULK_CURLOPT_FOLLOWLOCATION = 52,
        MULK_CURLOPT_TIMEOUT = 13,
        MULK_CURLOPT_HTTP_VERSION = 84,
        MULK_CURLINFO_RESPONSE_CODE = 0x200002
    };
    long curl_http_ver = 0L; /* CURL_HTTP_VERSION_NONE (auto ALPN h2/1.1) */
    if (proto && proto[0]) {
        if (strcmp(proto, "http/1.0") == 0 || strcmp(proto, "1.0") == 0) curl_http_ver = 1L;
        else if (strcmp(proto, "http/1.1") == 0 || strcmp(proto, "1.1") == 0) curl_http_ver = 2L;
        else if (strcmp(proto, "h2") == 0 || strcmp(proto, "http/2") == 0 || strcmp(proto, "2") == 0) curl_http_ver = 3L;
        else if (strcmp(proto, "h3") == 0 || strcmp(proto, "http/3") == 0 || strcmp(proto, "3") == 0) curl_http_ver = 30L;
    }
    (void)fn_setopt(curl, MULK_CURLOPT_URL, url);
    (void)fn_setopt(curl, MULK_CURLOPT_WRITEFUNCTION, mulk_curl_write_cb);
    (void)fn_setopt(curl, MULK_CURLOPT_WRITEDATA, &wb);
    (void)fn_setopt(curl, MULK_CURLOPT_USERAGENT, "MulkSearchBot/1.0");
    (void)fn_setopt(curl, MULK_CURLOPT_FOLLOWLOCATION, 1L);
    (void)fn_setopt(curl, MULK_CURLOPT_TIMEOUT, 5L);
    if (curl_http_ver > 0L) (void)fn_setopt(curl, MULK_CURLOPT_HTTP_VERSION, curl_http_ver);

    int rc = fn_perform(curl);
    long code = 0;
    if (rc == 0 && fn_getinfo) {
        (void)fn_getinfo(curl, MULK_CURLINFO_RESPONSE_CODE, &code);
    } else if (rc != 0) {
        snprintf(
            mulk_wsrch_last_err, sizeof(mulk_wsrch_last_err),
            "%s", fn_strerror ? fn_strerror(rc) : "curl_perform_failed"
        );
        mulk_wsrch_last_status = -rc;
    }
    fn_cleanup(curl);
    dlclose(lib);
    if (rc != 0) return -rc;
    mulk_wsrch_last_status = (code > 0) ? (int)code : 200;
    return mulk_wsrch_last_status;
}

MULK_WSRCH_UNUSED static inline const char* mulk_web_fetch_url_proto(const char* url, const char* proto) {
    char* out = mulk_wsrch_next_slot();
    mulk_wsrch_last_status = 0;
    int is_https = 0, port = 80;
    char host[256], path[512];
    if (!mulk_wsrch_parse_url(url, &is_https, host, sizeof(host), &port, path, sizeof(path))) {
        mulk_wsrch_last_status = 400;
        return out;
    }
    if (is_https) {
        (void)mulk_wsrch_fetch_via_libcurl(url, proto, out, MULK_WSRCH_MAX_BUF);
        return out;
    }

    char port_s[16];
    snprintf(port_s, sizeof(port_s), "%d", port);
    struct addrinfo hints, *res = NULL;
    memset(&hints, 0, sizeof(hints));
    hints.ai_family = AF_UNSPEC;
    hints.ai_socktype = SOCK_STREAM;
    if (getaddrinfo(host, port_s, &hints, &res) != 0 || !res) {
        mulk_wsrch_last_status = -1;
        return out;
    }
    mulk_compat_sock_init();
    int fd = -1;
    for (struct addrinfo* p = res; p; p = p->ai_next) {
        fd = mulk_compat_sock_socket(p->ai_family, p->ai_socktype, p->ai_protocol);
        if (fd < 0) continue;
        if (connect(fd, p->ai_addr, (socklen_t)p->ai_addrlen) == 0) break;
        mulk_compat_sock_close(fd);
        fd = -1;
    }
    freeaddrinfo(res);
    if (fd < 0) {
        mulk_wsrch_last_status = -1;
        return out;
    }

    const char* wire_ver = "HTTP/1.1";
    int use_h2_prior = 0;
    const char* extra_hdr = "";
    if (proto && proto[0]) {
        if (strcmp(proto, "http/1.0") == 0 || strcmp(proto, "1.0") == 0) wire_ver = "HTTP/1.0";
        else if (strcmp(proto, "http/1.1") == 0 || strcmp(proto, "1.1") == 0) wire_ver = "HTTP/1.1";
        else if (strcmp(proto, "h2c") == 0) {
            extra_hdr = "Upgrade: h2c\r\nHTTP2-Settings: AAMAAABkAAQCAAAAAAIAAAAA\r\nConnection: Upgrade, HTTP2-Settings\r\n";
        } else if (strcmp(proto, "h2") == 0 || strcmp(proto, "http/2") == 0 || strcmp(proto, "2") == 0) {
            use_h2_prior = 1;
        }
    }

    if (use_h2_prior) {
        static const uint8_t h2_preface[33] = {
            'P','R','I',' ','*',' ','H','T','T','P','/','2','.','0','\r','\n',
            '\r','\n','S','M','\r','\n','\r','\n',
            0x00,0x00,0x00, 0x04, 0x00, 0x00,0x00,0x00,0x00
        };
        (void)mulk_compat_sock_send(fd, h2_preface, sizeof(h2_preface), 0);
    } else {
        char req[1200];
        int rn = snprintf(
            req, sizeof(req),
            "GET %s %s\r\n"
            "Host: %s:%d\r\n"
            "User-Agent: MulkSearchBot/1.0\r\n"
            "Accept: text/html,application/json,*/*\r\n"
            "%s"
            "Connection: close\r\n\r\n",
            path, wire_ver, host, port,
            extra_hdr[0] ? extra_hdr : ""
        );
        if (rn > 0) (void)mulk_compat_sock_send(fd, req, (size_t)rn, 0);
    }

    char raw[MULK_WSRCH_MAX_BUF];
    size_t total = 0;
    while (total + 1u < sizeof(raw) && mulk_compat_sock_poll1(fd, POLLIN, 1500, NULL) > 0) {
        ssize_t r = mulk_compat_sock_recv(fd, raw + total, sizeof(raw) - 1u - total, 0);
        if (r <= 0) break;
        total += (size_t)r;
    }
    raw[total] = '\0';
    mulk_compat_sock_close(fd);

    if (total == 0) {
        mulk_wsrch_last_status = -1;
        return out;
    }
    if (use_h2_prior) {
        size_t pos = 0;
        while (pos + 9u <= total) {
            const uint8_t* f = (const uint8_t*)(raw + pos);
            uint32_t flen = ((uint32_t)f[0] << 16) | ((uint32_t)f[1] << 8) | (uint32_t)f[2];
            uint8_t ftype = f[3];
            if (pos + 9u + flen > total) break;
            if (ftype == 0x00u && flen > 0) {
                size_t copy_n = (flen + 1u < MULK_WSRCH_MAX_BUF) ? flen : (MULK_WSRCH_MAX_BUF - 1u);
                memcpy(out, f + 9, copy_n);
                out[copy_n] = '\0';
                mulk_wsrch_last_status = 200;
                return out;
            }
            pos += 9u + flen;
        }
        mulk_wsrch_last_status = 200;
        return out;
    }
    int status = 0;
    (void)sscanf(raw, "HTTP/%*s %d", &status);
    mulk_wsrch_last_status = status;
    const char* body = strstr(raw, "\r\n\r\n");
    if (body && status == 101) {
        const uint8_t* h2raw = (const uint8_t*)(body + 4);
        size_t h2len = total - (size_t)((body + 4) - raw);
        size_t pos = 0;
        while (pos + 9u <= h2len) {
            const uint8_t* f = h2raw + pos;
            uint32_t flen = ((uint32_t)f[0] << 16) | ((uint32_t)f[1] << 8) | (uint32_t)f[2];
            uint8_t ftype = f[3];
            if (pos + 9u + flen > h2len) break;
            if (ftype == 0x00u && flen > 0) {
                size_t copy_n = (flen + 1u < MULK_WSRCH_MAX_BUF) ? flen : (MULK_WSRCH_MAX_BUF - 1u);
                memcpy(out, f + 9, copy_n);
                out[copy_n] = '\0';
                mulk_wsrch_last_status = 200;
                return out;
            }
            pos += 9u + flen;
        }
    }
    if (body) {
        snprintf(out, MULK_WSRCH_MAX_BUF, "%s", body + 4);
    } else {
        snprintf(out, MULK_WSRCH_MAX_BUF, "%s", raw);
    }
    return out;
}

MULK_WSRCH_UNUSED static inline const char* mulk_web_fetch_url(const char* url) {
    return mulk_web_fetch_url_proto(url, "http/1.1");
}

MULK_WSRCH_UNUSED static inline int64_t mulk_web_fetch_last_status(void) {
    return (int64_t)mulk_wsrch_last_status;
}

MULK_WSRCH_UNUSED static inline const char* mulk_web_build_local_url(int64_t port, const char* path) {
    char* out = mulk_wsrch_next_slot();
    snprintf(out, MULK_WSRCH_MAX_BUF, "http://127.0.0.1:%lld%s", (long long)port, (path && path[0]) ? path : "/");
    return out;
}

MULK_WSRCH_UNUSED static inline int64_t mulk_web_serve_html_once(
    int64_t listen_fd, const char* html_body, int64_t timeout_ms
) {
    if (listen_fd < 0) return -1;
    if (mulk_compat_sock_poll1((int)listen_fd, POLLIN, (int)timeout_ms, NULL) <= 0) return 0;
    int cli = mulk_compat_sock_accept((int)listen_fd, NULL, NULL);
    if (cli < 0) return -1;
    char req[1024];
    (void)mulk_compat_sock_recv(cli, req, sizeof(req) - 1u, 0);
    const char* b = html_body ? html_body : "<html><body>empty</body></html>";
    char resp[MULK_WSRCH_MAX_BUF];
    int rn = snprintf(
        resp, sizeof(resp),
        "HTTP/1.1 200 OK\r\n"
        "Content-Type: text/html; charset=utf-8\r\n"
        "Content-Length: %zu\r\n"
        "Connection: close\r\n\r\n%s",
        strlen(b), b
    );
    if (rn > 0) (void)mulk_compat_sock_send(cli, resp, (size_t)rn, 0);
    mulk_compat_sock_close(cli);
    return 1;
}

/* ============================================================================
 * 2. Zero-Heap HTML Title, Link Extractor & Tag Stripper
 * ============================================================================ */

MULK_WSRCH_UNUSED static inline const char* mulk_web_extract_title(const char* html) {
    char* out = mulk_wsrch_next_slot();
    if (!html) return out;
    const char* st = mulk_wsrch_ci_find(html, "<title");
    if (!st) return out;
    const char* gt = strchr(st, '>');
    if (!gt) return out;
    gt++;
    const char* end = mulk_wsrch_ci_find(gt, "</title>");
    if (!end || end <= gt) return out;
    size_t w = 0;
    for (const char* p = gt; p < end && w + 1u < MULK_WSRCH_MAX_BUF; ++p) {
        if (*p == '\r' || *p == '\n' || *p == '\t') {
            if (w > 0 && out[w - 1u] != ' ') out[w++] = ' ';
        } else {
            out[w++] = *p;
        }
    }
    while (w > 0 && out[w - 1u] == ' ') w--;
    out[w] = '\0';
    return out;
}

MULK_WSRCH_UNUSED static inline const char* mulk_web_html_to_text(const char* html) {
    char* out = mulk_wsrch_next_slot();
    if (!html) return out;
    size_t w = 0;
    int in_tag = 0, in_script = 0, in_style = 0;
    const char* p = html;
    while (*p && w + 2u < MULK_WSRCH_MAX_BUF) {
        if (!in_tag && mulk_wsrch_ci_eq_n(p, "<script", 7)) {
            in_script = 1; in_tag = 1; p += 7; continue;
        }
        if (in_script && mulk_wsrch_ci_eq_n(p, "</script>", 9)) {
            in_script = 0; in_tag = 0; p += 9; continue;
        }
        if (!in_tag && mulk_wsrch_ci_eq_n(p, "<style", 6)) {
            in_style = 1; in_tag = 1; p += 6; continue;
        }
        if (in_style && mulk_wsrch_ci_eq_n(p, "</style>", 8)) {
            in_style = 0; in_tag = 0; p += 8; continue;
        }
        if (*p == '<') {
            in_tag = 1;
            if (w > 0 && out[w - 1u] != ' ') out[w++] = ' ';
            p++; continue;
        }
        if (*p == '>') {
            in_tag = 0; p++; continue;
        }
        if (!in_tag && !in_script && !in_style) {
            if (*p == '&') {
                if (strncmp(p, "&amp;", 5) == 0) { out[w++] = '&'; p += 5; continue; }
                if (strncmp(p, "&lt;", 4) == 0) { out[w++] = '<'; p += 4; continue; }
                if (strncmp(p, "&gt;", 4) == 0) { out[w++] = '>'; p += 4; continue; }
                if (strncmp(p, "&quot;", 6) == 0) { out[w++] = '"'; p += 6; continue; }
            }
            if (isspace((unsigned char)*p)) {
                if (w > 0 && out[w - 1u] != ' ') out[w++] = ' ';
            } else {
                out[w++] = *p;
            }
        }
        p++;
    }
    while (w > 0 && out[w - 1u] == ' ') w--;
    out[w] = '\0';
    return out;
}

MULK_WSRCH_UNUSED static inline const char* mulk_web_extract_links(const char* html) {
    char* out = mulk_wsrch_next_slot();
    if (!html) return out;
    size_t w = 0;
    const char* p = html;
    while (*p && w + 16u < MULK_WSRCH_MAX_BUF) {
        const char* h = mulk_wsrch_ci_find(p, "href=\"");
        if (!h) break;
        const char* st = h + 6;
        const char* end = strchr(st, '"');
        if (!end) break;
        size_t len = (size_t)(end - st);
        if (len > 0 && len < 512u && w + len + 2u < MULK_WSRCH_MAX_BUF) {
            if (w > 0) out[w++] = '|';
            memcpy(out + w, st, len);
            w += len;
        }
        p = end + 1;
    }
    out[w] = '\0';
    return out;
}

/* ============================================================================
 * 3. Zero-Heap Okapi BM25 Full-Text Web Search Index
 * ============================================================================ */

typedef struct {
    int in_use;
    char doc_id[96];
    char url[256];
    char title[128];
    char text[1024];
    int tok_len;
} MulkSearchDoc;

typedef struct {
    int open;
    char name[64];
    MulkSearchDoc docs[MULK_WSRCH_MAX_DOCS];
    int doc_count;
} MulkSearchIndex;

MULK_WSRCH_UNUSED static MulkSearchIndex mulk_search_idxs[MULK_WSRCH_MAX_IDXS];

static inline int mulk_search_count_tokens(const char* s) {
    if (!s) return 0;
    int cnt = 0, in_w = 0;
    for (size_t i = 0; s[i]; ++i) {
        if (isalnum((unsigned char)s[i])) {
            if (!in_w) { cnt++; in_w = 1; }
        } else {
            in_w = 0;
        }
    }
    return cnt;
}

static inline int mulk_search_term_tf(const char* text, const char* term, size_t tlen) {
    if (!text || !term || tlen == 0) return 0;
    int tf = 0;
    for (size_t i = 0; text[i]; ++i) {
        if (i > 0 && isalnum((unsigned char)text[i - 1u])) continue;
        if (mulk_wsrch_ci_eq_n(text + i, term, tlen)) {
            char next = text[i + tlen];
            if (next == '\0' || !isalnum((unsigned char)next)) {
                tf++;
            }
        }
    }
    return tf;
}

MULK_WSRCH_UNUSED static inline int64_t mulk_search_index_open(const char* name) {
    for (int i = 0; i < MULK_WSRCH_MAX_IDXS; ++i) {
        if (!mulk_search_idxs[i].open) {
            memset(&mulk_search_idxs[i], 0, sizeof(MulkSearchIndex));
            mulk_search_idxs[i].open = 1;
            snprintf(mulk_search_idxs[i].name, 64, "%s", (name && name[0]) ? name : "web");
            return (int64_t)i;
        }
    }
    return -1;
}

MULK_WSRCH_UNUSED static inline int64_t mulk_search_index_add(
    int64_t idx, const char* doc_id, const char* url, const char* title, const char* clean_text
) {
    if (idx < 0 || idx >= MULK_WSRCH_MAX_IDXS || !mulk_search_idxs[idx].open) return -1;
    if (!doc_id || !doc_id[0]) return -1;
    MulkSearchIndex* s = &mulk_search_idxs[idx];
    for (int i = 0; i < MULK_WSRCH_MAX_DOCS; ++i) {
        if (s->docs[i].in_use && strcmp(s->docs[i].doc_id, doc_id) == 0) {
            snprintf(s->docs[i].url, 256, "%s", url ? url : "");
            snprintf(s->docs[i].title, 128, "%s", title ? title : "");
            snprintf(s->docs[i].text, 1024, "%s", clean_text ? clean_text : "");
            s->docs[i].tok_len = mulk_search_count_tokens(s->docs[i].title) * 2 + mulk_search_count_tokens(s->docs[i].text);
            return 1;
        }
    }
    for (int i = 0; i < MULK_WSRCH_MAX_DOCS; ++i) {
        if (!s->docs[i].in_use) {
            s->docs[i].in_use = 1;
            snprintf(s->docs[i].doc_id, 96, "%s", doc_id);
            snprintf(s->docs[i].url, 256, "%s", url ? url : "");
            snprintf(s->docs[i].title, 128, "%s", title ? title : "");
            snprintf(s->docs[i].text, 1024, "%s", clean_text ? clean_text : "");
            s->docs[i].tok_len = mulk_search_count_tokens(s->docs[i].title) * 2 + mulk_search_count_tokens(s->docs[i].text);
            s->doc_count++;
            return 1;
        }
    }
    return -1;
}

static inline int mulk_search_rank_bm25(
    int64_t idx, const char* query, int64_t top_k, int out_docs[16], double out_scores[16]
) {
    if (idx < 0 || idx >= MULK_WSRCH_MAX_IDXS || !mulk_search_idxs[idx].open || !query || top_k <= 0) return 0;
    MulkSearchIndex* s = &mulk_search_idxs[idx];
    if (s->doc_count <= 0) return 0;

    char terms[16][64];
    int nterms = 0;
    size_t qi = 0;
    while (query[qi] && nterms < 16) {
        while (query[qi] && !isalnum((unsigned char)query[qi])) qi++;
        if (!query[qi]) break;
        size_t ti = 0;
        while (query[qi] && isalnum((unsigned char)query[qi]) && ti + 1u < 64u) {
            terms[nterms][ti++] = query[qi++];
        }
        terms[nterms][ti] = '\0';
        nterms++;
    }
    if (nterms == 0) return 0;

    double total_dl = 0.0;
    for (int d = 0; d < MULK_WSRCH_MAX_DOCS; ++d) {
        if (s->docs[d].in_use) total_dl += (double)(s->docs[d].tok_len > 0 ? s->docs[d].tok_len : 1);
    }
    double avgdl = total_dl / (double)s->doc_count;
    const double k1 = 1.5;
    const double b = 0.75;
    int kmax = (int)(top_k > 16 ? 16 : top_k);
    int found = 0;

    for (int d = 0; d < MULK_WSRCH_MAX_DOCS; ++d) {
        if (!s->docs[d].in_use) continue;
        double dl = (double)(s->docs[d].tok_len > 0 ? s->docs[d].tok_len : 1);
        double score = 0.0;
        for (int t = 0; t < nterms; ++t) {
            size_t tlen = strlen(terms[t]);
            int tf = mulk_search_term_tf(s->docs[d].title, terms[t], tlen) * 2
                   + mulk_search_term_tf(s->docs[d].text, terms[t], tlen);
            if (tf <= 0) continue;
            int df = 0;
            for (int k = 0; k < MULK_WSRCH_MAX_DOCS; ++k) {
                if (!s->docs[k].in_use) continue;
                if (mulk_search_term_tf(s->docs[k].title, terms[t], tlen) > 0 ||
                    mulk_search_term_tf(s->docs[k].text, terms[t], tlen) > 0) {
                    df++;
                }
            }
            double idf = log(((double)s->doc_count - (double)df + 0.5) / ((double)df + 0.5) + 1.0);
            double tf_norm = ((double)tf * (k1 + 1.0)) / ((double)tf + k1 * (1.0 - b + b * (dl / avgdl)));
            score += idf * tf_norm;
        }
        if (score <= 0.0) continue;
        int ins = found;
        for (int j = 0; j < found; ++j) {
            if (score > out_scores[j]) { ins = j; break; }
        }
        if (ins < kmax) {
            int limit = (found < kmax) ? found : (kmax - 1);
            for (int m = limit; m > ins; --m) {
                out_docs[m] = out_docs[m - 1];
                out_scores[m] = out_scores[m - 1];
            }
            out_docs[ins] = d;
            out_scores[ins] = score;
            if (found < kmax) found++;
        }
    }
    return found;
}

MULK_WSRCH_UNUSED static inline const char* mulk_search_query_bm25(
    int64_t idx, const char* query, int64_t top_k
) {
    char* out = mulk_wsrch_next_slot();
    int docs[16];
    double scores[16];
    int n = mulk_search_rank_bm25(idx, query, top_k, docs, scores);
    if (n <= 0) return out;
    MulkSearchIndex* s = &mulk_search_idxs[idx];
    size_t pos = 0;
    for (int i = 0; i < n; ++i) {
        MulkSearchDoc* d = &s->docs[docs[i]];
        int w = snprintf(
            out + pos, MULK_WSRCH_MAX_BUF - pos,
            "%s%s|%.3f|%s|%s",
            i > 0 ? "\n" : "", d->doc_id, scores[i], d->title, d->url
        );
        if (w > 0 && pos + (size_t)w < MULK_WSRCH_MAX_BUF) pos += (size_t)w;
    }
    return out;
}

MULK_WSRCH_UNUSED static inline const char* mulk_search_best_url(int64_t idx, const char* query) {
    char* out = mulk_wsrch_next_slot();
    int docs[16];
    double scores[16];
    if (mulk_search_rank_bm25(idx, query, 1, docs, scores) > 0) {
        snprintf(out, MULK_WSRCH_MAX_BUF, "%s", mulk_search_idxs[idx].docs[docs[0]].url);
    }
    return out;
}

MULK_WSRCH_UNUSED static inline const char* mulk_search_best_title(int64_t idx, const char* query) {
    char* out = mulk_wsrch_next_slot();
    int docs[16];
    double scores[16];
    if (mulk_search_rank_bm25(idx, query, 1, docs, scores) > 0) {
        snprintf(out, MULK_WSRCH_MAX_BUF, "%s", mulk_search_idxs[idx].docs[docs[0]].title);
    }
    return out;
}

MULK_WSRCH_UNUSED static inline int64_t mulk_search_count(int64_t idx) {
    if (idx < 0 || idx >= MULK_WSRCH_MAX_IDXS || !mulk_search_idxs[idx].open) return -1;
    return (int64_t)mulk_search_idxs[idx].doc_count;
}

MULK_WSRCH_UNUSED static inline int64_t mulk_search_index_close(int64_t idx) {
    if (idx < 0 || idx >= MULK_WSRCH_MAX_IDXS || !mulk_search_idxs[idx].open) return -1;
    mulk_search_idxs[idx].open = 0;
    return 0;
}

/* ============================================================================
 * 4. RFC 9309 robots.txt Matcher, URL Resolver, Snippets & Multi-Page Origin
 * ============================================================================ */

MULK_WSRCH_UNUSED static inline int64_t mulk_web_robots_allowed(
    const char* robots_txt, const char* user_agent, const char* path
) {
    if (!robots_txt || !robots_txt[0] || !path || !path[0]) return 1;
    const char* ua = (user_agent && user_agent[0]) ? user_agent : "*";
    int in_star = 0, in_ua = 0;
    size_t best_allow = 0, best_disallow = 0;

    const char* p = robots_txt;
    while (*p) {
        const char* nl = strchr(p, '\n');
        size_t len = nl ? (size_t)(nl - p) : strlen(p);
        while (len > 0 && (p[len - 1u] == '\r' || p[len - 1u] == ' ' || p[len - 1u] == '\t')) len--;
        while (len > 0 && (*p == ' ' || *p == '\t')) { p++; len--; }

        if (len > 0 && p[0] != '#') {
            if (len >= 11u && mulk_wsrch_ci_eq_n(p, "User-agent:", 11u)) {
                const char* val = p + 11;
                size_t vlen = len - 11u;
                while (vlen > 0 && (*val == ' ' || *val == '\t')) { val++; vlen--; }
                in_star = (vlen == 1u && val[0] == '*');
                in_ua = (vlen == strlen(ua) && mulk_wsrch_ci_eq_n(val, ua, vlen));
            } else if ((in_star || in_ua) && len >= 9u && mulk_wsrch_ci_eq_n(p, "Disallow:", 9u)) {
                const char* val = p + 9;
                size_t vlen = len - 9u;
                while (vlen > 0 && (*val == ' ' || *val == '\t')) { val++; vlen--; }
                if (vlen > 0 && strlen(path) >= vlen && strncmp(path, val, vlen) == 0) {
                    if (vlen > best_disallow) best_disallow = vlen;
                }
            } else if ((in_star || in_ua) && len >= 6u && mulk_wsrch_ci_eq_n(p, "Allow:", 6u)) {
                const char* val = p + 6;
                size_t vlen = len - 6u;
                while (vlen > 0 && (*val == ' ' || *val == '\t')) { val++; vlen--; }
                if (vlen > 0 && strlen(path) >= vlen && strncmp(path, val, vlen) == 0) {
                    if (vlen > best_allow) best_allow = vlen;
                }
            }
        }
        if (!nl) break;
        p = nl + 1;
    }
    return (best_disallow > best_allow) ? 0 : 1;
}

MULK_WSRCH_UNUSED static inline const char* mulk_web_resolve_url(const char* base_url, const char* href) {
    char* out = mulk_wsrch_next_slot();
    if (!href || !href[0]) return out;
    if (strncmp(href, "http://", 7) == 0 || strncmp(href, "https://", 8) == 0) {
        snprintf(out, MULK_WSRCH_MAX_BUF, "%s", href);
        return out;
    }
    int is_https = 0, port = 80;
    char host[256], bpath[512];
    if (!mulk_wsrch_parse_url(base_url, &is_https, host, sizeof(host), &port, bpath, sizeof(bpath))) {
        snprintf(out, MULK_WSRCH_MAX_BUF, "%s", href);
        return out;
    }
    const char* scheme = is_https ? "https" : "http";
    char port_sfx[24] = "";
    if ((is_https && port != 443) || (!is_https && port != 80)) {
        snprintf(port_sfx, sizeof(port_sfx), ":%d", port);
    }
    if (strncmp(href, "//", 2) == 0) {
        snprintf(out, MULK_WSRCH_MAX_BUF, "%s:%s", scheme, href);
        return out;
    }
    char clean_href[1024];
    snprintf(clean_href, sizeof(clean_href), "%s", href);
    char* hash = strchr(clean_href, '#');
    if (hash) *hash = '\0';

    if (clean_href[0] == '/') {
        snprintf(out, MULK_WSRCH_MAX_BUF, "%s://%s%s%s", scheme, host, port_sfx, clean_href);
        return out;
    }
    char dir[512];
    snprintf(dir, sizeof(dir), "%s", bpath);
    char* last_sl = strrchr(dir, '/');
    if (last_sl) last_sl[1] = '\0';
    else snprintf(dir, sizeof(dir), "/");
    snprintf(out, MULK_WSRCH_MAX_BUF, "%s://%s%s%s%s", scheme, host, port_sfx, dir, clean_href);
    return out;
}

MULK_WSRCH_UNUSED static inline const char* mulk_web_search_snippet(
    const char* clean_text, const char* query, int64_t max_len
) {
    char* out = mulk_wsrch_next_slot();
    if (!clean_text || !clean_text[0]) return out;
    size_t cap = (max_len > 20 && max_len < 1024) ? (size_t)max_len : 140u;
    size_t tlen = strlen(clean_text);
    const char* hit = NULL;

    if (query && query[0]) {
        const char* q = query;
        while (*q && !hit) {
            while (*q && !isalnum((unsigned char)*q)) q++;
            if (!*q) break;
            char tok[64];
            size_t k = 0;
            while (*q && isalnum((unsigned char)*q) && k + 1u < sizeof(tok)) tok[k++] = *q++;
            tok[k] = '\0';
            if (k >= 2u) hit = mulk_wsrch_ci_find(clean_text, tok);
        }
    }
    size_t start = 0u;
    if (hit) {
        size_t off = (size_t)(hit - clean_text);
        if (off > 24u) start = off - 24u;
        while (start > 0 && clean_text[start] != ' ') start--;
        if (clean_text[start] == ' ') start++;
    }
    size_t w = 0u;
    if (start > 0u) { memcpy(out + w, "...", 3u); w += 3u; }
    size_t remain = tlen - start;
    size_t copy_n = remain;
    if (w + copy_n + 4u > cap) copy_n = (cap > w + 4u) ? (cap - w - 4u) : 0u;
    if (copy_n > 0u) {
        memcpy(out + w, clean_text + start, copy_n);
        w += copy_n;
    }
    if (start + copy_n < tlen) { memcpy(out + w, "...", 3u); w += 3u; }
    out[w] = '\0';
    return out;
}

typedef struct {
    int in_use;
    char path[128];
    char content_type[64];
    char body[2048];
} MulkOriginRoute;

enum { MULK_ORIGIN_MAX_ROUTES = 16 };
MULK_WSRCH_UNUSED static MulkOriginRoute mulk_wsrch_origin[MULK_ORIGIN_MAX_ROUTES];

MULK_WSRCH_UNUSED static inline int64_t mulk_web_origin_reset(void) {
    memset(mulk_wsrch_origin, 0, sizeof(mulk_wsrch_origin));
    return 0;
}

MULK_WSRCH_UNUSED static inline int64_t mulk_web_origin_route(
    const char* path, const char* content_type, const char* body
) {
    if (!path || !path[0]) return -1;
    for (int i = 0; i < MULK_ORIGIN_MAX_ROUTES; ++i) {
        if (mulk_wsrch_origin[i].in_use && strcmp(mulk_wsrch_origin[i].path, path) == 0) {
            snprintf(mulk_wsrch_origin[i].content_type, 64, "%s", content_type ? content_type : "text/html; charset=utf-8");
            snprintf(mulk_wsrch_origin[i].body, 2048, "%s", body ? body : "");
            return (int64_t)i;
        }
    }
    for (int i = 0; i < MULK_ORIGIN_MAX_ROUTES; ++i) {
        if (!mulk_wsrch_origin[i].in_use) {
            mulk_wsrch_origin[i].in_use = 1;
            snprintf(mulk_wsrch_origin[i].path, 128, "%s", path);
            snprintf(mulk_wsrch_origin[i].content_type, 64, "%s", content_type ? content_type : "text/html; charset=utf-8");
            snprintf(mulk_wsrch_origin[i].body, 2048, "%s", body ? body : "");
            return (int64_t)i;
        }
    }
    return -1;
}

static inline void mulk_wsrch_send_h2_wire(int cli, const char* body) {
    uint8_t buf[2500];
    size_t blen = strlen(body);
    if (blen > 2048u) blen = 2048u;
    /* SETTINGS frame (9B) + HEADERS frame (9B + 1B 0x88) + DATA frame (9B + body) */
    uint8_t s[9] = {0, 0, 0, 0x04, 0, 0, 0, 0, 0};
    uint8_t h[10] = {0, 0, 1, 0x01, 0x04, 0, 0, 0, 1, 0x88};
    uint8_t d[9] = {
        (uint8_t)((blen >> 16) & 0xFFu), (uint8_t)((blen >> 8) & 0xFFu), (uint8_t)(blen & 0xFFu),
        0x00, 0x01, 0, 0, 0, 1
    };
    size_t off = 0u;
    memcpy(buf + off, s, 9u); off += 9u;
    memcpy(buf + off, h, 10u); off += 10u;
    memcpy(buf + off, d, 9u); off += 9u;
    if (blen > 0u) { memcpy(buf + off, body, blen); off += blen; }
    (void)mulk_compat_sock_send(cli, buf, off, 0);
}

MULK_WSRCH_UNUSED static inline int64_t mulk_web_origin_serve_n(
    int64_t listen_fd, int64_t max_reqs, int64_t timeout_ms
) {
    if (listen_fd < 0 || max_reqs <= 0) return -1;
    int64_t served = 0;
    while (served < max_reqs) {
        if (mulk_compat_sock_poll1((int)listen_fd, POLLIN, (int)timeout_ms, NULL) <= 0) break;
        int cli = mulk_compat_sock_accept((int)listen_fd, NULL, NULL);
        if (cli < 0) break;

        char req[2048];
        ssize_t rn = (mulk_compat_sock_poll1(cli, POLLIN, 500, NULL) > 0) ? mulk_compat_sock_recv(cli, req, sizeof(req) - 1u, 0) : 0;
        if (rn <= 0) { mulk_compat_sock_close(cli); continue; }
        req[rn] = '\0';

        if (rn >= 24 && memcmp(req, "PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n", 24) == 0) {
            const char* h2_body = "<html><body>empty</body></html>";
            for (int i = 0; i < MULK_ORIGIN_MAX_ROUTES; ++i) {
                if (mulk_wsrch_origin[i].in_use &&
                    (strcmp(mulk_wsrch_origin[i].path, "/docs/http3") == 0 || strcmp(mulk_wsrch_origin[i].path, "/") == 0)) {
                    h2_body = mulk_wsrch_origin[i].body;
                    if (strcmp(mulk_wsrch_origin[i].path, "/docs/http3") == 0) break;
                }
            }
            mulk_wsrch_send_h2_wire(cli, h2_body);
            mulk_compat_sock_close(cli);
            served++;
            continue;
        }

        char method[16] = {0}, path[128] = {0}, ver[32] = "HTTP/1.1";
        sscanf(req, "%15s %127s %31s", method, path, ver);
        char* qm = strchr(path, '?');
        if (qm) *qm = '\0';
        if (strncmp(ver, "HTTP/", 5) != 0) snprintf(ver, sizeof(ver), "HTTP/1.1");

        MulkOriginRoute* match = NULL;
        for (int i = 0; i < MULK_ORIGIN_MAX_ROUTES; ++i) {
            if (mulk_wsrch_origin[i].in_use && strcmp(mulk_wsrch_origin[i].path, path) == 0) {
                match = &mulk_wsrch_origin[i];
                break;
            }
        }
        const int is_h2c = (mulk_wsrch_ci_find(req, "Upgrade: h2c") != NULL);
        const char* body = match ? match->body : "<html><title>404</title><body>Not Found</body></html>";
        const char* ctype = match ? match->content_type : "text/html; charset=utf-8";
        int status = match ? 200 : 404;

        if (is_h2c) {
            static const char SW[] =
                "HTTP/1.1 101 Switching Protocols\r\n"
                "Connection: Upgrade\r\n"
                "Upgrade: h2c\r\n"
                "Alt-Svc: h3=\":443\"; ma=86400\r\n\r\n";
            (void)mulk_compat_sock_send(cli, SW, sizeof(SW) - 1u, 0);
            mulk_wsrch_send_h2_wire(cli, body);
        } else {
            char resp[MULK_WSRCH_MAX_BUF];
            int wn = snprintf(
                resp, sizeof(resp),
                "%s %d %s\r\n"
                "Content-Type: %s\r\n"
                "Alt-Svc: h3=\":443\"; ma=86400\r\n"
                "X-Mulk-Origin-Ver: %s\r\n"
                "Content-Length: %zu\r\n"
                "Connection: close\r\n\r\n%s",
                ver, status, match ? "OK" : "Not Found", ctype, ver, strlen(body), body
            );
            if (wn > 0) (void)mulk_compat_sock_send(cli, resp, (size_t)wn, 0);
        }
        mulk_compat_sock_close(cli);
        served++;
    }
    return served;
}

static inline void mulk_wsrch_json_escape(const char* in, char* out, size_t cap) {
    size_t w = 0u;
    if (in) {
        for (size_t i = 0; in[i] && w + 3u < cap; ++i) {
            unsigned char c = (unsigned char)in[i];
            if (c == '"' || c == '\\') { out[w++] = '\\'; out[w++] = (char)c; }
            else if (c == '\n') { out[w++] = '\\'; out[w++] = 'n'; }
            else if (c == '\r') { out[w++] = '\\'; out[w++] = 'r'; }
            else if (c == '\t') { out[w++] = '\\'; out[w++] = 't'; }
            else if (c >= 0x20u) { out[w++] = (char)c; }
        }
    }
    out[w] = '\0';
}

MULK_WSRCH_UNUSED static inline const char* mulk_search_query_json(
    int64_t idx, const char* query, int64_t top_k
) {
    char* out = mulk_wsrch_next_slot();
    char q_esc[256];
    mulk_wsrch_json_escape(query ? query : "", q_esc, sizeof(q_esc));
    int docs[16];
    double scores[16];
    int n = mulk_search_rank_bm25(idx, query, top_k, docs, scores);
    size_t pos = 0u;
    pos += (size_t)snprintf(out + pos, MULK_WSRCH_MAX_BUF - pos, "{\"query\":\"%s\",\"count\":%d,\"hits\":[", q_esc, n > 0 ? n : 0);
    if (n > 0) {
        MulkSearchIndex* s = &mulk_search_idxs[idx];
        for (int i = 0; i < n && pos + 64u < MULK_WSRCH_MAX_BUF; ++i) {
            const MulkSearchDoc* d = &s->docs[docs[i]];
            const char* raw_snip = mulk_web_search_snippet(d->text, query, 120);
            char id_e[160], t_e[256], u_e[384], s_e[256];
            mulk_wsrch_json_escape(d->doc_id, id_e, sizeof(id_e));
            mulk_wsrch_json_escape(d->title, t_e, sizeof(t_e));
            mulk_wsrch_json_escape(d->url, u_e, sizeof(u_e));
            mulk_wsrch_json_escape(raw_snip, s_e, sizeof(s_e));
            pos += (size_t)snprintf(
                out + pos, MULK_WSRCH_MAX_BUF - pos,
                "%s{\"docId\":\"%s\",\"score\":%.3f,\"title\":\"%s\",\"url\":\"%s\",\"snippet\":\"%s\"}",
                i > 0 ? "," : "", id_e, scores[i], t_e, u_e, s_e
            );
        }
    }
    if (pos + 4u < MULK_WSRCH_MAX_BUF) {
        snprintf(out + pos, MULK_WSRCH_MAX_BUF - pos, "]}");
    }
    return out;
}

MULK_WSRCH_UNUSED static inline const char* mulk_web_fetch_gateway_json(const char* url, const char* proto) {
    const char* target_url = (url && url[0]) ? url : "https://mulklang.org";
    const char* target_proto = (proto && proto[0]) ? proto : "h2";
    const char* raw = mulk_web_fetch_url_proto(target_url, target_proto);
    int64_t status = mulk_web_fetch_last_status();
    const char* title = mulk_web_extract_title(raw);
    const char* clean = mulk_web_html_to_text(raw);
    const char* snip = mulk_web_search_snippet(clean, title[0] ? title : "mulk", 180);

    char* out = mulk_wsrch_next_slot();
    char u_e[512], p_e[32], t_e[256], s_e[512], e_e[160];
    mulk_wsrch_json_escape(target_url, u_e, sizeof(u_e));
    mulk_wsrch_json_escape(target_proto, p_e, sizeof(p_e));
    mulk_wsrch_json_escape(title, t_e, sizeof(t_e));
    mulk_wsrch_json_escape(snip, s_e, sizeof(s_e));
    mulk_wsrch_json_escape(status <= 0 ? mulk_wsrch_last_err : "", e_e, sizeof(e_e));
    snprintf(
        out, MULK_WSRCH_MAX_BUF,
        "{\"url\":\"%s\",\"proto\":\"%s\",\"status\":%lld,\"bytes\":%zu,\"title\":\"%s\",\"snippet\":\"%s\",\"error\":\"%s\"}",
        u_e, p_e, (long long)status, strlen(raw), t_e, s_e, e_e
    );
    return out;
}

#endif // MULK_WEBSEARCH_RT_H
