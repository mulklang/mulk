// std/fmt/text_rt.h
// Zero-Heap Ultra-Fast Text, Config & Tabular Parsers:
// JSON (RFC 8259) + JSONC/JSON5 + NDJSON, TOML v1.0, YAML 1.2 Core, RFC 4180 CSV/TSV, XML & INI/.properties
#ifndef MULK_FMT_TEXT_RT_H
#define MULK_FMT_TEXT_RT_H

#include <ctype.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#if defined(__GNUC__) || defined(__clang__)
#define MULK_FMT_UNUSED __attribute__((unused))
#else
#define MULK_FMT_UNUSED
#endif

enum {
    MULK_FMT_SLOTS = 32,
    MULK_FMT_BUF = 4096,
    MULK_FMT_MAX_DYN = 16777216
};

MULK_FMT_UNUSED static _Thread_local char mulk_fmt_slots[MULK_FMT_SLOTS][MULK_FMT_BUF];
MULK_FMT_UNUSED static _Thread_local char* mulk_fmt_dyn_slots[MULK_FMT_SLOTS] = {0};
MULK_FMT_UNUSED static _Thread_local size_t mulk_fmt_dyn_caps[MULK_FMT_SLOTS] = {0};
MULK_FMT_UNUSED static _Thread_local size_t mulk_fmt_slot_idx = 0;

static inline char* mulk_fmt_next_slot_sized(size_t need, size_t* out_cap) {
    size_t idx = mulk_fmt_slot_idx;
    mulk_fmt_slot_idx = (idx + 1u) % MULK_FMT_SLOTS;
    if (need <= (size_t)MULK_FMT_BUF) {
        char* s = mulk_fmt_slots[idx];
        s[0] = '\0';
        if (out_cap) *out_cap = (size_t)MULK_FMT_BUF;
        return s;
    }
    if (need > (size_t)MULK_FMT_MAX_DYN) need = (size_t)MULK_FMT_MAX_DYN;
    if (need > mulk_fmt_dyn_caps[idx]) {
        size_t ncap = mulk_fmt_dyn_caps[idx] ? mulk_fmt_dyn_caps[idx] : 8192u;
        while (ncap < need && ncap < (size_t)MULK_FMT_MAX_DYN) ncap *= 2u;
        if (ncap < need) ncap = need;
        char* nb = (char*)realloc(mulk_fmt_dyn_slots[idx], ncap);
        if (!nb) {
            char* s = mulk_fmt_slots[idx];
            s[0] = '\0';
            if (out_cap) *out_cap = (size_t)MULK_FMT_BUF;
            return s;
        }
        mulk_fmt_dyn_slots[idx] = nb;
        mulk_fmt_dyn_caps[idx] = ncap;
    }
    mulk_fmt_dyn_slots[idx][0] = '\0';
    if (out_cap) *out_cap = mulk_fmt_dyn_caps[idx];
    return mulk_fmt_dyn_slots[idx];
}

static inline char* mulk_fmt_next_slot(void) {
    return mulk_fmt_next_slot_sized((size_t)MULK_FMT_BUF, NULL);
}

#define MULK_FMT_IS_WS(c) ((unsigned char)(c) <= ' ' && ((c) == ' ' || (c) == '\t' || (c) == '\r' || (c) == '\n'))
#define MULK_FMT_IS_DIGIT(c) ((unsigned)((c) - '0') < 10u)

static inline const char* mulk_fmt_skip_ws(const char* p) {
    if (!p) return NULL;
    while (MULK_FMT_IS_WS(*p)) p++;
    return p;
}

/* ============================================================================
 * 1. JSON (RFC 8259) + JSONC / JSON5 + NDJSON Engine
 * ============================================================================ */

static inline const char* mulk_json_skip_value(const char* p);

static inline const char* mulk_json_skip_string(const char* p) {
    if (!p || *p != '"') return NULL;
    p++;
    for (;;) {
        unsigned char c = (unsigned char)*p;
        if (c == '"') return p + 1;
        if (c == '\\') {
            if (!p[1]) return NULL;
            p += 2;
        } else if (c == '\0') {
            return NULL;
        } else {
            p++;
        }
    }
}

static inline const char* mulk_json_skip_value(const char* p) {
    p = mulk_fmt_skip_ws(p);
    if (!p || !*p) return NULL;
    unsigned char ch = (unsigned char)*p;
    if (ch == '"') return mulk_json_skip_string(p);
    if (ch == '{') {
        p = mulk_fmt_skip_ws(p + 1);
        if (*p == '}') return p + 1;
        while (*p) {
            p = mulk_fmt_skip_ws(p);
            if (*p != '"') return NULL;
            p = mulk_json_skip_string(p);
            if (!p) return NULL;
            p = mulk_fmt_skip_ws(p);
            if (*p != ':') return NULL;
            p = mulk_json_skip_value(p + 1);
            if (!p) return NULL;
            p = mulk_fmt_skip_ws(p);
            if (*p == ',') { p++; continue; }
            if (*p == '}') return p + 1;
            return NULL;
        }
        return NULL;
    }
    if (ch == '[') {
        p = mulk_fmt_skip_ws(p + 1);
        if (*p == ']') return p + 1;
        while (*p) {
            p = mulk_json_skip_value(p);
            if (!p) return NULL;
            p = mulk_fmt_skip_ws(p);
            if (*p == ',') { p++; continue; }
            if (*p == ']') return p + 1;
            return NULL;
        }
        return NULL;
    }
    if (ch == 't' && memcmp(p, "true", 4) == 0) return p + 4;
    if (ch == 'f' && memcmp(p, "false", 5) == 0) return p + 5;
    if (ch == 'n' && memcmp(p, "null", 4) == 0) return p + 4;
    if (ch == '-' || MULK_FMT_IS_DIGIT(ch)) {
        if (*p == '-') p++;
        if (!MULK_FMT_IS_DIGIT(*p)) return NULL;
        p++;
        while (MULK_FMT_IS_DIGIT(*p)) p++;
        if (*p == '.') {
            p++;
            if (!MULK_FMT_IS_DIGIT(*p)) return NULL;
            p++;
            while (MULK_FMT_IS_DIGIT(*p)) p++;
        }
        if (*p == 'e' || *p == 'E') {
            p++;
            if (*p == '+' || *p == '-') p++;
            if (!MULK_FMT_IS_DIGIT(*p)) return NULL;
            p++;
            while (MULK_FMT_IS_DIGIT(*p)) p++;
        }
        return p;
    }
    return NULL;
}

enum {
    MULK_JIDX_SLOTS = 512,
    MULK_JIDX_BUF = 16777216
};

typedef struct {
    uint64_t hash;
    size_t off;
    size_t vlen;
    uint8_t plen;
    uint8_t kind; /* 1=str, 2=num, 3=true, 4=false, 5=null */
    char path[64];
} MulkJsonIdxEntry;

typedef struct {
    int valid;
    size_t len;
    const char* last_src;
    char* copy;
    size_t copy_cap;
    MulkJsonIdxEntry entries[MULK_JIDX_SLOTS];
} MulkJsonIdxCache;

MULK_FMT_UNUSED static _Thread_local MulkJsonIdxCache mulk_jidx_cache;

static inline uint64_t mulk_json_fnv1a(const char* s, size_t n) {
    uint64_t h = 14695981039346656037ULL;
    for (size_t i = 0; i < n; ++i) {
        h ^= (uint64_t)(unsigned char)s[i];
        h *= 1099511628211ULL;
    }
    return h ? h : 1ULL;
}

static inline void mulk_jidx_insert(
    MulkJsonIdxCache* c, const char* path, size_t plen, size_t off, size_t vlen, uint8_t kind
) {
    if (plen == 0u || plen >= 64u) return;
    uint64_t h = mulk_json_fnv1a(path, plen);
    size_t slot = (size_t)(h & (MULK_JIDX_SLOTS - 1u));
    for (size_t step = 0; step < MULK_JIDX_SLOTS; ++step) {
        size_t idx = (slot + step) & (MULK_JIDX_SLOTS - 1u);
        MulkJsonIdxEntry* e = &c->entries[idx];
        if (e->hash == 0ULL) {
            e->hash = h;
            e->off = off;
            e->vlen = vlen;
            e->plen = (uint8_t)plen;
            e->kind = kind;
            memcpy(e->path, path, plen);
            e->path[plen] = '\0';
            return;
        }
        if (e->hash == h && e->plen == (uint8_t)plen && memcmp(e->path, path, plen) == 0) {
            return; /* First key wins (matches mulk_json_find_path) */
        }
    }
}

static inline const MulkJsonIdxEntry* mulk_jidx_lookup(const MulkJsonIdxCache* c, const char* path) {
    if (!path || !path[0]) return NULL;
    size_t plen = strlen(path);
    if (plen >= 64u) return NULL;
    uint64_t h = mulk_json_fnv1a(path, plen);
    size_t slot = (size_t)(h & (MULK_JIDX_SLOTS - 1u));
    for (size_t step = 0; step < MULK_JIDX_SLOTS; ++step) {
        size_t idx = (slot + step) & (MULK_JIDX_SLOTS - 1u);
        const MulkJsonIdxEntry* e = &c->entries[idx];
        if (e->hash == 0ULL) return NULL;
        if (e->hash == h && e->plen == (uint8_t)plen && memcmp(e->path, path, plen) == 0) {
            return e;
        }
    }
    return NULL;
}

static inline int mulk_jidx_store_copy(MulkJsonIdxCache* c, const char* json, size_t total) {
    if (total >= (size_t)MULK_JIDX_BUF) return 0;
    size_t need = total + 1u;
    if (need > c->copy_cap) {
        size_t ncap = c->copy_cap ? c->copy_cap : 4096u;
        while (ncap < need && ncap < (size_t)MULK_JIDX_BUF) ncap *= 2u;
        if (ncap < need) ncap = need;
        char* nb = (char*)realloc(c->copy, ncap);
        if (!nb) return 0;
        c->copy = nb;
        c->copy_cap = ncap;
    }
    memcpy(c->copy, json, total + 1u);
    c->len = total;
    c->last_src = json;
    c->valid = 1;
    return 1;
}

static inline int mulk_json_parse_validate_index(const char* json) {
    if (!json) return 0;
    const char* p = mulk_fmt_skip_ws(json);
    if (!p || !*p) return 0;

    if (*p != '{') {
        const char* end = mulk_json_skip_value(p);
        if (!end) return 0;
        end = mulk_fmt_skip_ws(end);
        return (*end == '\0') ? 1 : 0;
    }

    MulkJsonIdxCache* c = &mulk_jidx_cache;
    c->valid = 0;
    for (size_t i = 0; i < MULK_JIDX_SLOTS; ++i) c->entries[i].hash = 0ULL;

    typedef struct {
        uint8_t is_arr;
        uint16_t path_prev_len;
        uint8_t arr_depth_snap;
    } JFrame;
    JFrame stack[32];
    int sp = 0;
    uint8_t arr_depth = 0;
    char path_buf[128];
    uint16_t path_len = 0;

    p++;
    p = mulk_fmt_skip_ws(p);
    if (*p == '}') {
        p = mulk_fmt_skip_ws(p + 1);
        if (*p != '\0') return 0;
        size_t total = (size_t)(p - json);
        (void)mulk_jidx_store_copy(c, json, total);
        return 1;
    }
    stack[sp].is_arr = 0;
    stack[sp].path_prev_len = 0;
    stack[sp].arr_depth_snap = 0;
    sp = 1;

    while (sp > 0) {
        JFrame* top = &stack[sp - 1];
        p = mulk_fmt_skip_ws(p);
        uint16_t saved_len = path_len;
        if (!top->is_arr) {
            if (*p != '"') return 0;
            const char* ks = p + 1;
            const char* ke = mulk_json_skip_string(p);
            if (!ke) return 0;
            size_t kl = (size_t)((ke - 1) - ks);
            p = mulk_fmt_skip_ws(ke);
            if (*p != ':') return 0;
            p = mulk_fmt_skip_ws(p + 1);
            if (arr_depth == 0u && path_len + kl + 2u < sizeof(path_buf)) {
                if (path_len > 0u) path_buf[path_len++] = '.';
                memcpy(path_buf + path_len, ks, kl);
                path_len = (uint16_t)(path_len + kl);
            }
        }

        unsigned char ch = (unsigned char)*p;
        if (ch == '{') {
            p = mulk_fmt_skip_ws(p + 1);
            if (*p == '}') {
                p++;
                path_len = saved_len;
            } else {
                if (sp >= 32) return 0;
                stack[sp].is_arr = 0;
                stack[sp].path_prev_len = saved_len;
                stack[sp].arr_depth_snap = arr_depth;
                sp++;
                continue;
            }
        } else if (ch == '[') {
            p = mulk_fmt_skip_ws(p + 1);
            if (*p == ']') {
                p++;
                path_len = saved_len;
            } else {
                if (sp >= 32) return 0;
                stack[sp].is_arr = 1;
                stack[sp].path_prev_len = saved_len;
                stack[sp].arr_depth_snap = arr_depth;
                sp++;
                arr_depth++;
                continue;
            }
        } else {
            const char* vstart = p;
            const char* vend = NULL;
            uint8_t kind = 0;
            if (ch == '"') {
                vend = mulk_json_skip_string(p);
                kind = 1;
            } else if (ch == 't' && memcmp(p, "true", 4) == 0) {
                vend = p + 4;
                kind = 3;
            } else if (ch == 'f' && memcmp(p, "false", 5) == 0) {
                vend = p + 5;
                kind = 4;
            } else if (ch == 'n' && memcmp(p, "null", 4) == 0) {
                vend = p + 4;
                kind = 5;
            } else if (ch == '-' || MULK_FMT_IS_DIGIT(ch)) {
                if (*p == '-') p++;
                if (!MULK_FMT_IS_DIGIT(*p)) return 0;
                p++;
                while (MULK_FMT_IS_DIGIT(*p)) p++;
                if (*p == '.') {
                    p++;
                    if (!MULK_FMT_IS_DIGIT(*p)) return 0;
                    p++;
                    while (MULK_FMT_IS_DIGIT(*p)) p++;
                }
                if (*p == 'e' || *p == 'E') {
                    p++;
                    if (*p == '+' || *p == '-') p++;
                    if (!MULK_FMT_IS_DIGIT(*p)) return 0;
                    p++;
                    while (MULK_FMT_IS_DIGIT(*p)) p++;
                }
                vend = p;
                kind = 2;
            }
            if (!vend) return 0;
            size_t voff = (size_t)(vstart - json);
            size_t vlen = (size_t)(vend - vstart);
            if (arr_depth == 0u && path_len > saved_len && voff < MULK_JIDX_BUF && vlen < MULK_JIDX_BUF) {
                mulk_jidx_insert(c, path_buf, path_len, voff, vlen, kind);
            }
            p = vend;
            path_len = saved_len;
        }

        for (;;) {
            p = mulk_fmt_skip_ws(p);
            if (*p == ',') {
                p++;
                break;
            }
            char expect = stack[sp - 1].is_arr ? ']' : '}';
            if (*p != expect) return 0;
            p++;
            path_len = stack[sp - 1].path_prev_len;
            arr_depth = stack[sp - 1].arr_depth_snap;
            sp--;
            if (sp == 0) goto done_parse;
        }
    }

done_parse:
    p = mulk_fmt_skip_ws(p);
    if (*p != '\0') return 0;
    {
        size_t total = (size_t)(p - json);
        (void)mulk_jidx_store_copy(c, json, total);
    }
    return 1;
}

static inline const MulkJsonIdxCache* mulk_jidx_match_or_warm(const char* json) {
    if (!json) return NULL;
    MulkJsonIdxCache* c = &mulk_jidx_cache;
    if (c->valid && c->copy && c->copy[0] == json[0]) {
        const char* nul = (const char*)memchr(json, '\0', c->len + 1u);
        if (nul && (size_t)(nul - json) == c->len && memcmp(c->copy, json, c->len) == 0) {
            return c;
        }
    }
    return NULL;
}

MULK_FMT_UNUSED static inline int64_t mulk_json_validate(const char* json) {
    if (!json) return 0;
    const MulkJsonIdxCache* hit = mulk_jidx_match_or_warm(json);
    if (hit) return 1;
    return mulk_json_parse_validate_index(json) ? 1 : 0;
}

/* Strip JSONC/JSON5 comments and trailing commas outside strings -> strict RFC 8259 JSON */
MULK_FMT_UNUSED static inline const char* mulk_json_strip_comments(const char* src) {
    if (!src) return mulk_fmt_next_slot();
    size_t slen = strlen(src);
    size_t cap = 0;
    char* out = mulk_fmt_next_slot_sized(slen + 2u, &cap);
    size_t w = 0;
    int in_str = 0;
    for (size_t i = 0; src[i] && w + 2u < cap; ++i) {
        char c = src[i];
        if (in_str) {
            out[w++] = c;
            if (c == '\\' && src[i + 1u] && w + 2u < cap) {
                out[w++] = src[++i];
            } else if (c == '"') {
                in_str = 0;
            }
            continue;
        }
        if (c == '"') {
            in_str = 1;
            out[w++] = c;
            continue;
        }
        if (c == '/' && src[i + 1u] == '/') {
            i += 2u;
            while (src[i] && src[i] != '\n') i++;
            if (src[i] == '\n') out[w++] = '\n';
            continue;
        }
        if (c == '/' && src[i + 1u] == '*') {
            i += 2u;
            while (src[i] && !(src[i] == '*' && src[i + 1u] == '/')) i++;
            if (src[i] == '*') i++;
            continue;
        }
        if (c == ',') {
            size_t j = i + 1u;
            while (src[j] == ' ' || src[j] == '\t' || src[j] == '\r' || src[j] == '\n') j++;
            if (src[j] == '}' || src[j] == ']') continue;
        }
        out[w++] = c;
    }
    out[w] = '\0';
    return out;
}

static inline const char* mulk_json_find_path(const char* json, const char* path) {
    const char* cur = mulk_fmt_skip_ws(json);
    if (!cur || !*cur) return NULL;
    if (!path || !path[0]) return cur;

    const char* pp = path;
    while (*pp && cur) {
        cur = mulk_fmt_skip_ws(cur);
        if (*pp == '.') { pp++; continue; }
        if (*pp == '[') {
            pp++;
            char* endp = NULL;
            long idx = strtol(pp, &endp, 10);
            if (endp == pp || *endp != ']' || idx < 0 || *cur != '[') return NULL;
            pp = endp + 1;
            cur = mulk_fmt_skip_ws(cur + 1);
            if (*cur == ']') return NULL;
            for (long k = 0; k < idx; ++k) {
                cur = mulk_json_skip_value(cur);
                if (!cur) return NULL;
                cur = mulk_fmt_skip_ws(cur);
                if (*cur != ',') return NULL;
                cur = mulk_fmt_skip_ws(cur + 1);
            }
            continue;
        }
        const char* ktok = pp;
        while (*pp && *pp != '.' && *pp != '[') pp++;
        size_t kw = (size_t)(pp - ktok);
        if (*cur != '{') return NULL;
        cur = mulk_fmt_skip_ws(cur + 1);
        int found = 0;
        while (*cur && *cur != '}') {
            if (*cur != '"') return NULL;
            const char* kstart = cur + 1;
            const char* kend = mulk_json_skip_string(cur);
            if (!kend) return NULL;
            size_t klen = (size_t)((kend - 1) - kstart);
            const char* colon = mulk_fmt_skip_ws(kend);
            if (!colon || *colon != ':') return NULL;
            const char* val = mulk_fmt_skip_ws(colon + 1);
            if (klen == kw && memcmp(kstart, ktok, kw) == 0) {
                cur = val;
                found = 1;
                break;
            }
            const char* after = mulk_json_skip_value(val);
            if (!after) return NULL;
            after = mulk_fmt_skip_ws(after);
            if (*after == ',') cur = mulk_fmt_skip_ws(after + 1);
            else break;
        }
        if (!found) return NULL;
    }
    return cur;
}

static inline void mulk_json_decode_str(const char* p, char* out, size_t cap) {
    out[0] = '\0';
    if (!p || *p != '"' || cap == 0u) return;
    p++;
    const char* start = p;
    while (*p && *p != '"' && *p != '\\') p++;
    if (*p == '"') {
        size_t len = (size_t)(p - start);
        if (len >= cap) len = cap - 1u;
        if (len > 0u) memcpy(out, start, len);
        out[len] = '\0';
        return;
    }
    size_t w = (size_t)(p - start);
    if (w >= cap) w = cap - 1u;
    if (w > 0u) memcpy(out, start, w);
    while (*p && *p != '"' && w + 1u < cap) {
        if (*p == '\\' && p[1]) {
            p++;
            switch (*p) {
                case 'n': out[w++] = '\n'; break;
                case 'r': out[w++] = '\r'; break;
                case 't': out[w++] = '\t'; break;
                case '"': out[w++] = '"'; break;
                case '\\': out[w++] = '\\'; break;
                case '/': out[w++] = '/'; break;
                default: out[w++] = *p; break;
            }
        } else {
            out[w++] = *p;
        }
        p++;
    }
    out[w] = '\0';
}

static inline int64_t mulk_json_fast_i64(const char* v, int64_t def_val) {
    if (!v) return def_val;
    int neg = 0;
    const char* p = v;
    if (*p == '-') { neg = 1; p++; }
    if (!MULK_FMT_IS_DIGIT(*p)) return def_val;
    uint64_t uv = 0;
    size_t digits = 0;
    while (MULK_FMT_IS_DIGIT(*p)) {
        if (digits >= 18u) return strtoll(v, NULL, 10);
        uv = uv * 10ULL + (uint64_t)(*p - '0');
        digits++;
        p++;
    }
    return neg ? -(int64_t)uv : (int64_t)uv;
}

static inline const char* mulk_json_resolve_fast(
    const char* json, const char* path, const MulkJsonIdxEntry** out_entry
) {
    if (out_entry) *out_entry = NULL;
    if (!json || !path) return NULL;
    static _Thread_local const char* miss_ptr = NULL;
    const MulkJsonIdxCache* hit = mulk_jidx_match_or_warm(json);
    if (!hit && miss_ptr == json) {
        if (mulk_json_parse_validate_index(json)) hit = &mulk_jidx_cache;
    }
    if (hit) {
        const MulkJsonIdxEntry* e = mulk_jidx_lookup(hit, path);
        if (e) {
            if (out_entry) *out_entry = e;
            return json + e->off;
        }
        return mulk_json_find_path(json, path);
    }
    miss_ptr = json;
    return mulk_json_find_path(json, path);
}

static inline int mulk_json_val_is_null(const char* v) {
    if (!v || memcmp(v, "null", 4) != 0) return 0;
    char nxt = v[4];
    return nxt == '\0' || MULK_FMT_IS_WS(nxt) || nxt == ',' || nxt == '}' || nxt == ']';
}

MULK_FMT_UNUSED static inline bool mulk_json_is_null(const char* json, const char* path) {
    const MulkJsonIdxEntry* e = NULL;
    const char* v = mulk_json_resolve_fast(json, path, &e);
    if (!v) return false;
    if (e) return e->kind == 5u;
    return mulk_json_val_is_null(v) ? true : false;
}

MULK_FMT_UNUSED static inline const char* mulk_json_get_str(const char* json, const char* path) {
    const MulkJsonIdxEntry* e = NULL;
    const char* v = mulk_json_resolve_fast(json, path, &e);
    if (!v) return mulk_fmt_next_slot();
    if ((e && e->kind == 5u) || mulk_json_val_is_null(v)) {
        return mulk_fmt_next_slot();
    }
    if (e && e->kind == 1u && e->vlen >= 2u) {
        size_t inner = (size_t)e->vlen - 2u;
        if (memchr(v + 1, '\\', inner) == NULL) {
            size_t cap = 0;
            char* out = mulk_fmt_next_slot_sized(inner + 1u, &cap);
            if (inner >= cap) inner = cap - 1u;
            if (inner > 0u) memcpy(out, v + 1, inner);
            out[inner] = '\0';
            return out;
        }
    }
    if (*v == '"') {
        const char* end = mulk_json_skip_string(v);
        size_t need = end && end > v ? (size_t)(end - v) + 1u : (size_t)MULK_FMT_BUF;
        size_t cap = 0;
        char* out = mulk_fmt_next_slot_sized(need, &cap);
        mulk_json_decode_str(v, out, cap);
        return out;
    }
    if (e && e->vlen > 0u) {
        size_t len = (size_t)e->vlen;
        size_t cap = 0;
        char* out = mulk_fmt_next_slot_sized(len + 1u, &cap);
        if (len >= cap) len = cap - 1u;
        memcpy(out, v, len);
        out[len] = '\0';
        return out;
    }
    const char* end = mulk_json_skip_value(v);
    if (end && end > v) {
        size_t len = (size_t)(end - v);
        size_t cap = 0;
        char* out = mulk_fmt_next_slot_sized(len + 1u, &cap);
        if (len >= cap) len = cap - 1u;
        memcpy(out, v, len);
        out[len] = '\0';
        return out;
    }
    return mulk_fmt_next_slot();
}

MULK_FMT_UNUSED static inline int64_t mulk_json_get_i64(const char* json, const char* path, int64_t def_val) {
    const MulkJsonIdxEntry* e = NULL;
    const char* v = mulk_json_resolve_fast(json, path, &e);
    if (e) {
        if (e->kind != 2u) return def_val;
        return mulk_json_fast_i64(v, def_val);
    }
    return mulk_json_fast_i64(v, def_val);
}

MULK_FMT_UNUSED static inline double mulk_json_get_f64(const char* json, const char* path, double def_val) {
    const char* v = mulk_json_resolve_fast(json, path, NULL);
    if (!v || (*v != '-' && !MULK_FMT_IS_DIGIT(*v))) return def_val;
    return strtod(v, NULL);
}

MULK_FMT_UNUSED static inline int64_t mulk_json_get_bool(const char* json, const char* path, int64_t def_val) {
    const MulkJsonIdxEntry* e = NULL;
    const char* v = mulk_json_resolve_fast(json, path, &e);
    if (!v) return def_val;
    if (e) {
        if (e->kind == 3u) return 1;
        if (e->kind == 4u) return 0;
        return def_val;
    }
    if (memcmp(v, "true", 4) == 0) return 1;
    if (memcmp(v, "false", 5) == 0) return 0;
    return def_val;
}

MULK_FMT_UNUSED static inline const char* mulk_json_minify(const char* json) {
    if (!json) return mulk_fmt_next_slot();
    size_t slen = strlen(json);
    size_t cap = 0;
    char* out = mulk_fmt_next_slot_sized(slen + 1u, &cap);
    size_t w = 0;
    int in_str = 0;
    for (size_t i = 0; json[i] && w + 1u < cap; ++i) {
        char c = json[i];
        if (in_str) {
            out[w++] = c;
            if (c == '\\' && json[i + 1u] && w + 1u < cap) out[w++] = json[++i];
            else if (c == '"') in_str = 0;
        } else {
            if (c == '"') in_str = 1;
            if (c == ' ' || c == '\t' || c == '\r' || c == '\n') continue;
            out[w++] = c;
        }
    }
    out[w] = '\0';
    return out;
}

MULK_FMT_UNUSED static inline int64_t mulk_ndjson_count(const char* ndjson) {
    if (!ndjson) return 0;
    int64_t cnt = 0;
    const char* p = ndjson;
    while (*p) {
        const char* nl = strchr(p, '\n');
        size_t len = nl ? (size_t)(nl - p) : strlen(p);
        while (len > 0 && isspace((unsigned char)p[len - 1u])) len--;
        const char* q = p;
        while (len > 0 && isspace((unsigned char)*q)) { q++; len--; }
        if (len > 0) cnt++;
        if (!nl) break;
        p = nl + 1;
    }
    return cnt;
}

MULK_FMT_UNUSED static inline const char* mulk_ndjson_at(const char* ndjson, int64_t target_idx) {
    char* out = mulk_fmt_next_slot();
    if (!ndjson || target_idx < 0) return out;
    int64_t idx = 0;
    const char* p = ndjson;
    while (*p) {
        const char* nl = strchr(p, '\n');
        size_t len = nl ? (size_t)(nl - p) : strlen(p);
        while (len > 0 && isspace((unsigned char)p[len - 1u])) len--;
        const char* q = p;
        while (len > 0 && isspace((unsigned char)*q)) { q++; len--; }
        if (len > 0) {
            if (idx == target_idx) {
                if (len >= MULK_FMT_BUF) len = MULK_FMT_BUF - 1u;
                memcpy(out, q, len);
                out[len] = '\0';
                return out;
            }
            idx++;
        }
        if (!nl) break;
        p = nl + 1;
    }
    return out;
}

/* ============================================================================
 * 2. TOML v1.0 Zero-Heap Parser & TOML -> JSON Converter
 * ============================================================================ */

static inline void mulk_toml_strip_comment_trim(const char* line, size_t len, char* out, size_t cap) {
    int in_dq = 0, in_sq = 0;
    size_t clean_len = 0;
    for (size_t i = 0; i < len; ++i) {
        char c = line[i];
        if (!in_sq && c == '"' && (i == 0 || line[i - 1u] != '\\')) in_dq = !in_dq;
        else if (!in_dq && c == '\'') in_sq = !in_sq;
        else if (!in_dq && !in_sq && c == '#') break;
        clean_len = i + 1u;
    }
    size_t st = 0;
    while (st < clean_len && isspace((unsigned char)line[st])) st++;
    while (clean_len > st && isspace((unsigned char)line[clean_len - 1u])) clean_len--;
    size_t copy_n = clean_len - st;
    if (copy_n >= cap) copy_n = cap - 1u;
    if (copy_n > 0) memcpy(out, line + st, copy_n);
    out[copy_n] = '\0';
}

static inline void mulk_fmt_unquote_scalar(const char* raw, char* out, size_t cap) {
    size_t n = strlen(raw);
    if (n >= 2u && ((raw[0] == '"' && raw[n - 1u] == '"') || (raw[0] == '\'' && raw[n - 1u] == '\''))) {
        size_t cpy = n - 2u;
        if (cpy >= cap) cpy = cap - 1u;
        memcpy(out, raw + 1, cpy);
        out[cpy] = '\0';
    } else {
        snprintf(out, cap, "%s", raw);
    }
}

static inline int mulk_toml_lookup_raw(const char* toml, const char* key_path, char* out_val, size_t cap) {
    if (!toml || !key_path || !key_path[0]) return 0;
    char cur_sec[160] = "";
    const char* p = toml;
    char ln[1024];
    while (*p) {
        const char* nl = strchr(p, '\n');
        size_t len = nl ? (size_t)(nl - p) : strlen(p);
        mulk_toml_strip_comment_trim(p, len, ln, sizeof(ln));
        if (ln[0] == '[' && ln[1] != '\0') {
            size_t l = strlen(ln);
            if (ln[0] == '[' && ln[1] == '[' && l >= 4u && ln[l - 1u] == ']' && ln[l - 2u] == ']') {
                size_t sn = l - 4u;
                if (sn >= sizeof(cur_sec)) sn = sizeof(cur_sec) - 1u;
                memcpy(cur_sec, ln + 2, sn);
                cur_sec[sn] = '\0';
            } else if (ln[l - 1u] == ']') {
                size_t sn = l - 2u;
                if (sn >= sizeof(cur_sec)) sn = sizeof(cur_sec) - 1u;
                memcpy(cur_sec, ln + 1, sn);
                cur_sec[sn] = '\0';
            }
        } else if (ln[0] != '\0') {
            char* eq = strchr(ln, '=');
            if (eq && eq > ln) {
                size_t klen = (size_t)(eq - ln);
                while (klen > 0 && isspace((unsigned char)ln[klen - 1u])) klen--;
                char raw_k[128];
                if (klen >= sizeof(raw_k)) klen = sizeof(raw_k) - 1u;
                memcpy(raw_k, ln, klen);
                raw_k[klen] = '\0';
                char kname[128];
                mulk_fmt_unquote_scalar(raw_k, kname, sizeof(kname));

                char full_k[300];
                if (cur_sec[0]) snprintf(full_k, sizeof(full_k), "%s.%s", cur_sec, kname);
                else snprintf(full_k, sizeof(full_k), "%s", kname);

                if (strcmp(full_k, key_path) == 0) {
                    const char* vp = eq + 1;
                    while (*vp && isspace((unsigned char)*vp)) vp++;
                    snprintf(out_val, cap, "%s", vp);
                    return 1;
                }
            }
        }
        if (!nl) break;
        p = nl + 1;
    }
    return 0;
}

MULK_FMT_UNUSED static inline const char* mulk_toml_get_str(const char* toml, const char* key_path) {
    char* out = mulk_fmt_next_slot();
    char raw[1024];
    if (mulk_toml_lookup_raw(toml, key_path, raw, sizeof(raw))) {
        mulk_fmt_unquote_scalar(raw, out, MULK_FMT_BUF);
    }
    return out;
}

MULK_FMT_UNUSED static inline int64_t mulk_toml_get_i64(const char* toml, const char* key_path, int64_t def_val) {
    char raw[256];
    if (!mulk_toml_lookup_raw(toml, key_path, raw, sizeof(raw))) return def_val;
    char digits[128];
    size_t w = 0;
    for (size_t i = 0; raw[i] && w + 1u < sizeof(digits); ++i) {
        if (raw[i] == '_') continue;
        digits[w++] = raw[i];
    }
    digits[w] = '\0';
    if (!digits[0] || (digits[0] != '-' && !isdigit((unsigned char)digits[0]))) return def_val;
    return strtoll(digits, NULL, 10);
}

MULK_FMT_UNUSED static inline int64_t mulk_toml_get_bool(const char* toml, const char* key_path, int64_t def_val) {
    char raw[64];
    if (!mulk_toml_lookup_raw(toml, key_path, raw, sizeof(raw))) return def_val;
    if (strcmp(raw, "true") == 0) return 1;
    if (strcmp(raw, "false") == 0) return 0;
    return def_val;
}

static inline void mulk_fmt_emit_json_kv(
    char* out, size_t cap, size_t* w, int* first, const char* key, const char* vp
) {
    if (*w + 16u >= cap) return;
    if (!(*first)) out[(*w)++] = ',';
    *first = 0;
    if (vp[0] == '"' || vp[0] == '[' || vp[0] == '{' ||
        strcmp(vp, "true") == 0 || strcmp(vp, "false") == 0 || strcmp(vp, "null") == 0) {
        *w += (size_t)snprintf(out + *w, cap - *w, "\"%s\":%s", key, vp);
    } else if (vp[0] == '-' || isdigit((unsigned char)vp[0])) {
        char num[128];
        size_t nw = 0;
        for (size_t i = 0; vp[i] && nw + 1u < sizeof(num); ++i) {
            if (vp[i] != '_') num[nw++] = vp[i];
        }
        num[nw] = '\0';
        *w += (size_t)snprintf(out + *w, cap - *w, "\"%s\":%s", key, num);
    } else {
        char unq[512];
        mulk_fmt_unquote_scalar(vp, unq, sizeof(unq));
        *w += (size_t)snprintf(out + *w, cap - *w, "\"%s\":\"%s\"", key, unq);
    }
}

MULK_FMT_UNUSED static inline const char* mulk_toml_to_json(const char* toml) {
    char* out = mulk_fmt_next_slot();
    if (!toml) { snprintf(out, MULK_FMT_BUF, "{}"); return out; }
    size_t w = 0;
    out[w++] = '{';
    int in_sec = 0;
    int first_root = 1, first_sec = 1;
    const char* p = toml;
    char ln[1024];
    while (*p && w + 32u < MULK_FMT_BUF) {
        const char* nl = strchr(p, '\n');
        size_t len = nl ? (size_t)(nl - p) : strlen(p);
        mulk_toml_strip_comment_trim(p, len, ln, sizeof(ln));
        if (ln[0] == '[' && ln[1] != '\0') {
            size_t l = strlen(ln);
            if (ln[l - 1u] == ']') {
                size_t st = (ln[1] == '[') ? 2u : 1u;
                size_t en = (ln[1] == '[') ? l - 2u : l - 1u;
                size_t sn = (en > st) ? (en - st) : 0u;
                char sec[128];
                if (sn >= sizeof(sec)) sn = sizeof(sec) - 1u;
                memcpy(sec, ln + st, sn);
                sec[sn] = '\0';
                if (in_sec && w + 2u < MULK_FMT_BUF) out[w++] = '}';
                if (!first_root && w + 2u < MULK_FMT_BUF) out[w++] = ',';
                first_root = 0;
                w += (size_t)snprintf(out + w, MULK_FMT_BUF - w, "\"%s\":{", sec);
                in_sec = 1;
                first_sec = 1;
            }
        } else if (ln[0] != '\0') {
            char* eq = strchr(ln, '=');
            if (eq && eq > ln) {
                size_t klen = (size_t)(eq - ln);
                while (klen > 0 && isspace((unsigned char)ln[klen - 1u])) klen--;
                char raw_k[128], kname[128];
                if (klen >= sizeof(raw_k)) klen = sizeof(raw_k) - 1u;
                memcpy(raw_k, ln, klen);
                raw_k[klen] = '\0';
                mulk_fmt_unquote_scalar(raw_k, kname, sizeof(kname));

                const char* vp = eq + 1;
                while (*vp && isspace((unsigned char)*vp)) vp++;
                mulk_fmt_emit_json_kv(out, MULK_FMT_BUF, &w, in_sec ? &first_sec : &first_root, kname, vp);
            }
        }
        if (!nl) break;
        p = nl + 1;
    }
    if (in_sec && w + 2u < MULK_FMT_BUF) out[w++] = '}';
    if (w + 2u < MULK_FMT_BUF) out[w++] = '}';
    out[w] = '\0';
    return out;
}

/* ============================================================================
 * 3. YAML 1.2 Core Zero-Heap Indentation Parser & YAML -> JSON
 * ============================================================================ */

static inline int mulk_yaml_lookup_raw(const char* yaml, const char* key_path, char* out_val, size_t cap) {
    if (!yaml || !key_path || !key_path[0]) return 0;
    struct { int indent; char key[64]; int seq_idx; } stk[16];
    int depth = 0;

    const char* p = yaml;
    while (*p) {
        const char* nl = strchr(p, '\n');
        size_t raw_len = nl ? (size_t)(nl - p) : strlen(p);
        while (raw_len > 0 && p[raw_len - 1u] == '\r') raw_len--;

        int indent = 0;
        while ((size_t)indent < raw_len && p[indent] == ' ') indent++;
        char line[1024];
        size_t rem = (size_t)indent < raw_len ? raw_len - (size_t)indent : 0u;
        if (rem >= sizeof(line)) rem = sizeof(line) - 1u;
        if (rem > 0) memcpy(line, p + indent, rem);
        line[rem] = '\0';

        /* Strip trailing # comment */
        int in_sq = 0, in_dq = 0;
        for (size_t i = 0; line[i]; ++i) {
            if (!in_sq && line[i] == '"') in_dq = !in_dq;
            else if (!in_dq && line[i] == '\'') in_sq = !in_sq;
            else if (!in_dq && !in_sq && line[i] == '#' && (i == 0 || line[i - 1u] == ' ')) {
                line[i] = '\0';
                break;
            }
        }
        size_t l = strlen(line);
        while (l > 0 && isspace((unsigned char)line[l - 1u])) line[--l] = '\0';

        if (l > 0 && strcmp(line, "---") != 0 && strcmp(line, "...") != 0) {
            while (depth > 0 && stk[depth - 1].indent >= indent) depth--;

            if (line[0] == '-' && (line[1] == ' ' || line[1] == '\0')) {
                int idx = (depth > 0 && stk[depth - 1].indent == indent) ? ++stk[depth - 1].seq_idx : 0;
                const char* item = line + 1;
                while (*item == ' ') item++;
                if (depth > 0 && stk[depth - 1].indent != indent && depth < 16) {
                    stk[depth].indent = indent;
                    snprintf(stk[depth].key, 64, "[%d]", idx);
                    stk[depth].seq_idx = idx;
                    depth++;
                } else if (depth > 0) {
                    snprintf(stk[depth - 1].key, 64, "[%d]", idx);
                }
                char full[256] = "";
                for (int d = 0; d < depth; ++d) {
                    if (stk[d].key[0] == '[') strncat(full, stk[d].key, sizeof(full) - strlen(full) - 1u);
                    else {
                        if (full[0]) strncat(full, ".", sizeof(full) - strlen(full) - 1u);
                        strncat(full, stk[d].key, sizeof(full) - strlen(full) - 1u);
                    }
                }
                char* colon = strchr((char*)item, ':');
                if (colon && (colon[1] == ' ' || colon[1] == '\0')) {
                    *colon = '\0';
                    char ksub[64];
                    snprintf(ksub, sizeof(ksub), "%s.%s", full, item);
                    if (strcmp(ksub, key_path) == 0) {
                        const char* vp = colon + 1;
                        while (*vp == ' ') vp++;
                        snprintf(out_val, cap, "%s", vp);
                        return 1;
                    }
                } else if (strcmp(full, key_path) == 0) {
                    snprintf(out_val, cap, "%s", item);
                    return 1;
                }
            } else {
                char* colon = strchr(line, ':');
                if (colon && (colon[1] == ' ' || colon[1] == '\0')) {
                    *colon = '\0';
                    const char* vp = colon + 1;
                    while (*vp == ' ') vp++;
                    if (depth < 16) {
                        stk[depth].indent = indent;
                        snprintf(stk[depth].key, 64, "%s", line);
                        stk[depth].seq_idx = -1;
                        depth++;
                    }
                    char full[256] = "";
                    for (int d = 0; d < depth; ++d) {
                        if (stk[d].key[0] == '[') strncat(full, stk[d].key, sizeof(full) - strlen(full) - 1u);
                        else {
                            if (full[0]) strncat(full, ".", sizeof(full) - strlen(full) - 1u);
                            strncat(full, stk[d].key, sizeof(full) - strlen(full) - 1u);
                        }
                    }
                    if (*vp && strcmp(full, key_path) == 0) {
                        snprintf(out_val, cap, "%s", vp);
                        return 1;
                    }
                }
            }
        }
        if (!nl) break;
        p = nl + 1;
    }
    return 0;
}

MULK_FMT_UNUSED static inline const char* mulk_yaml_get_str(const char* yaml, const char* key_path) {
    char* out = mulk_fmt_next_slot();
    char raw[1024];
    if (mulk_yaml_lookup_raw(yaml, key_path, raw, sizeof(raw))) {
        mulk_fmt_unquote_scalar(raw, out, MULK_FMT_BUF);
    }
    return out;
}

MULK_FMT_UNUSED static inline int64_t mulk_yaml_get_i64(const char* yaml, const char* key_path, int64_t def_val) {
    char raw[128];
    if (!mulk_yaml_lookup_raw(yaml, key_path, raw, sizeof(raw))) return def_val;
    if (raw[0] != '-' && !isdigit((unsigned char)raw[0])) return def_val;
    return strtoll(raw, NULL, 10);
}

MULK_FMT_UNUSED static inline int64_t mulk_yaml_get_bool(const char* yaml, const char* key_path, int64_t def_val) {
    char raw[64];
    if (!mulk_yaml_lookup_raw(yaml, key_path, raw, sizeof(raw))) return def_val;
    if (strcmp(raw, "true") == 0 || strcmp(raw, "yes") == 0 || strcmp(raw, "on") == 0) return 1;
    if (strcmp(raw, "false") == 0 || strcmp(raw, "no") == 0 || strcmp(raw, "off") == 0) return 0;
    return def_val;
}

MULK_FMT_UNUSED static inline const char* mulk_yaml_to_json(const char* yaml) {
    char* out = mulk_fmt_next_slot();
    if (!yaml) { snprintf(out, MULK_FMT_BUF, "{}"); return out; }
    size_t w = 0;
    out[w++] = '{';
    struct { int indent; int first; } stk[16];
    int depth = 1;
    stk[0].indent = -1;
    stk[0].first = 1;

    const char* p = yaml;
    while (*p && w + 32u < MULK_FMT_BUF) {
        const char* nl = strchr(p, '\n');
        size_t raw_len = nl ? (size_t)(nl - p) : strlen(p);
        while (raw_len > 0 && p[raw_len - 1u] == '\r') raw_len--;
        int indent = 0;
        while ((size_t)indent < raw_len && p[indent] == ' ') indent++;
        char line[1024];
        size_t rem = (size_t)indent < raw_len ? raw_len - (size_t)indent : 0u;
        if (rem >= sizeof(line)) rem = sizeof(line) - 1u;
        if (rem > 0) memcpy(line, p + indent, rem);
        line[rem] = '\0';
        size_t l = strlen(line);
        while (l > 0 && isspace((unsigned char)line[l - 1u])) line[--l] = '\0';

        if (l > 0 && line[0] != '#' && line[0] != '-' && strcmp(line, "---") != 0 && strcmp(line, "...") != 0) {
            while (depth > 1 && indent <= stk[depth - 1].indent) {
                if (w + 2u < MULK_FMT_BUF) out[w++] = '}';
                depth--;
            }
            char* colon = strchr(line, ':');
            if (colon && (colon[1] == ' ' || colon[1] == '\0')) {
                *colon = '\0';
                const char* vp = colon + 1;
                while (*vp == ' ') vp++;
                if (*vp == '\0' || *vp == '#') {
                    if (!stk[depth - 1].first && w + 2u < MULK_FMT_BUF) out[w++] = ',';
                    stk[depth - 1].first = 0;
                    w += (size_t)snprintf(out + w, MULK_FMT_BUF - w, "\"%s\":{", line);
                    if (depth < 16) {
                        stk[depth].indent = indent;
                        stk[depth].first = 1;
                        depth++;
                    }
                } else {
                    mulk_fmt_emit_json_kv(out, MULK_FMT_BUF, &w, &stk[depth - 1].first, line, vp);
                }
            }
        }
        if (!nl) break;
        p = nl + 1;
    }
    while (depth > 0 && w + 2u < MULK_FMT_BUF) {
        out[w++] = '}';
        depth--;
    }
    out[w] = '\0';
    return out;
}

/* ============================================================================
 * 4. RFC 4180 CSV & TSV Streaming Zero-Heap Engine
 * ============================================================================ */

static inline int mulk_csv_extract_row_cell(
    const char* csv, int64_t target_row, int64_t target_col, char delim, char* out, size_t cap
) {
    out[0] = '\0';
    if (!csv || target_row < 0 || target_col < 0) return 0;
    int64_t row = 0, col = 0;
    int in_q = 0;
    size_t w = 0;
    for (size_t i = 0; csv[i]; ++i) {
        char c = csv[i];
        if (in_q) {
            if (c == '"') {
                if (csv[i + 1u] == '"') {
                    if (row == target_row && col == target_col && w + 1u < cap) out[w++] = '"';
                    i++;
                } else {
                    in_q = 0;
                }
            } else if (row == target_row && col == target_col && w + 1u < cap) {
                out[w++] = c;
            }
            continue;
        }
        if (c == '"') { in_q = 1; continue; }
        if (c == delim) {
            if (row == target_row && col == target_col) { out[w] = '\0'; return 1; }
            col++;
            continue;
        }
        if (c == '\r') continue;
        if (c == '\n') {
            if (row == target_row) {
                out[w] = '\0';
                return (col == target_col) ? 1 : 0;
            }
            row++;
            col = 0;
            w = 0;
            continue;
        }
        if (row == target_row && col == target_col && w + 1u < cap) out[w++] = c;
    }
    if (row == target_row && col == target_col) { out[w] = '\0'; return 1; }
    out[0] = '\0';
    return 0;
}

MULK_FMT_UNUSED static inline int64_t mulk_csv_row_count(const char* csv, int64_t has_header) {
    if (!csv || !csv[0]) return 0;
    int64_t rows = 0;
    int in_q = 0, non_empty = 0;
    for (size_t i = 0; csv[i]; ++i) {
        char c = csv[i];
        if (c == '"') in_q = !in_q;
        else if (!in_q && c == '\n') {
            if (non_empty) rows++;
            non_empty = 0;
            continue;
        }
        if (c != '\r' && c != '\n') non_empty = 1;
    }
    if (non_empty) rows++;
    return has_header ? (rows > 0 ? rows - 1 : 0) : rows;
}

MULK_FMT_UNUSED static inline int64_t mulk_csv_col_count(const char* csv, const char* delim_str) {
    if (!csv || !csv[0]) return 0;
    char d = (delim_str && delim_str[0]) ? delim_str[0] : ',';
    int64_t cols = 1;
    int in_q = 0;
    for (size_t i = 0; csv[i] && csv[i] != '\n'; ++i) {
        if (csv[i] == '"') in_q = !in_q;
        else if (!in_q && csv[i] == d) cols++;
    }
    return cols;
}

MULK_FMT_UNUSED static inline const char* mulk_csv_cell(
    const char* csv, int64_t row_idx, int64_t col_idx, const char* delim_str
) {
    char* out = mulk_fmt_next_slot();
    char d = (delim_str && delim_str[0]) ? delim_str[0] : ',';
    (void)mulk_csv_extract_row_cell(csv, row_idx, col_idx, d, out, MULK_FMT_BUF);
    return out;
}

MULK_FMT_UNUSED static inline const char* mulk_csv_cell_by_col(
    const char* csv, int64_t data_row_idx, const char* col_name, const char* delim_str
) {
    char* out = mulk_fmt_next_slot();
    if (!csv || !col_name || data_row_idx < 0) return out;
    char d = (delim_str && delim_str[0]) ? delim_str[0] : ',';
    int64_t ncols = mulk_csv_col_count(csv, delim_str);
    char hdr[128];
    for (int64_t c = 0; c < ncols; ++c) {
        if (mulk_csv_extract_row_cell(csv, 0, c, d, hdr, sizeof(hdr)) && strcmp(hdr, col_name) == 0) {
            (void)mulk_csv_extract_row_cell(csv, data_row_idx + 1, c, d, out, MULK_FMT_BUF);
            return out;
        }
    }
    return out;
}

MULK_FMT_UNUSED static inline double mulk_csv_sum_col_f64(
    const char* csv, const char* col_name, const char* delim_str
) {
    if (!csv || !col_name) return 0.0;
    char d = (delim_str && delim_str[0]) ? delim_str[0] : ',';
    int64_t ncols = mulk_csv_col_count(csv, delim_str);
    int64_t target_col = -1;
    char hdr[128];
    for (int64_t c = 0; c < ncols; ++c) {
        if (mulk_csv_extract_row_cell(csv, 0, c, d, hdr, sizeof(hdr)) && strcmp(hdr, col_name) == 0) {
            target_col = c;
            break;
        }
    }
    if (target_col < 0) return 0.0;
    int64_t nrows = mulk_csv_row_count(csv, 1);
    double total = 0.0;
    char cell[128];
    for (int64_t r = 0; r < nrows; ++r) {
        if (mulk_csv_extract_row_cell(csv, r + 1, target_col, d, cell, sizeof(cell)) && cell[0]) {
            total += strtod(cell, NULL);
        }
    }
    return total;
}

/* ============================================================================
 * 5. XML Core Tag/Attribute Reader & INI / .properties Parser
 * ============================================================================ */

MULK_FMT_UNUSED static inline const char* mulk_xml_get_text(const char* xml, const char* tag_path) {
    char* out = mulk_fmt_next_slot();
    if (!xml || !tag_path || !tag_path[0]) return out;
    const char* cur = xml;
    const char* end_scope = xml + strlen(xml);
    const char* pp = tag_path;
    while (*pp && cur < end_scope) {
        char tag[64];
        size_t tw = 0;
        while (*pp && *pp != '.' && tw + 1u < sizeof(tag)) tag[tw++] = *pp++;
        tag[tw] = '\0';
        if (*pp == '.') pp++;

        char open_pat[72], close_pat[72];
        snprintf(open_pat, sizeof(open_pat), "<%s", tag);
        snprintf(close_pat, sizeof(close_pat), "</%s>", tag);
        const char* st = strstr(cur, open_pat);
        if (!st || st >= end_scope) return out;
        char after_name = st[1 + tw];
        if (after_name != '>' && after_name != ' ' && after_name != '\t' && after_name != '/') return out;
        const char* gt = strchr(st, '>');
        if (!gt || gt >= end_scope) return out;
        const char* cl = strstr(gt + 1, close_pat);
        if (!cl || cl > end_scope) return out;
        cur = gt + 1;
        end_scope = cl;
    }
    size_t len = (size_t)(end_scope - cur);
    while (len > 0 && isspace((unsigned char)cur[0])) { cur++; len--; }
    while (len > 0 && isspace((unsigned char)cur[len - 1u])) len--;
    if (len >= MULK_FMT_BUF) len = MULK_FMT_BUF - 1u;
    if (len > 0) memcpy(out, cur, len);
    out[len] = '\0';
    return out;
}

MULK_FMT_UNUSED static inline const char* mulk_xml_get_attr(
    const char* xml, const char* tag_name, const char* attr_name
) {
    char* out = mulk_fmt_next_slot();
    if (!xml || !tag_name || !attr_name) return out;
    char pat[80];
    snprintf(pat, sizeof(pat), "<%s", tag_name);
    const char* st = strstr(xml, pat);
    if (!st) return out;
    const char* gt = strchr(st, '>');
    if (!gt) return out;
    char apat[80];
    snprintf(apat, sizeof(apat), "%s=\"", attr_name);
    const char* ap = strstr(st, apat);
    if (!ap || ap >= gt) return out;
    const char* vs = ap + strlen(apat);
    const char* ve = strchr(vs, '"');
    if (!ve || ve > gt) return out;
    size_t len = (size_t)(ve - vs);
    if (len >= MULK_FMT_BUF) len = MULK_FMT_BUF - 1u;
    if (len > 0) memcpy(out, vs, len);
    out[len] = '\0';
    return out;
}

MULK_FMT_UNUSED static inline const char* mulk_ini_get_str(
    const char* ini, const char* section, const char* key
) {
    char* out = mulk_fmt_next_slot();
    if (!ini || !key || !key[0]) return out;
    const char* target_sec = section ? section : "";
    char cur_sec[128] = "";
    const char* p = ini;
    while (*p) {
        const char* nl = strchr(p, '\n');
        size_t len = nl ? (size_t)(nl - p) : strlen(p);
        while (len > 0 && isspace((unsigned char)p[len - 1u])) len--;
        const char* q = p;
        while (len > 0 && isspace((unsigned char)*q)) { q++; len--; }
        if (len > 0 && q[0] != '#' && q[0] != ';') {
            if (q[0] == '[' && q[len - 1u] == ']') {
                size_t sn = len - 2u;
                if (sn >= sizeof(cur_sec)) sn = sizeof(cur_sec) - 1u;
                memcpy(cur_sec, q + 1, sn);
                cur_sec[sn] = '\0';
            } else if (strcmp(cur_sec, target_sec) == 0) {
                const char* eq = (const char*)memchr(q, '=', len);
                if (eq) {
                    size_t klen = (size_t)(eq - q);
                    while (klen > 0 && isspace((unsigned char)q[klen - 1u])) klen--;
                    if (klen == strlen(key) && strncmp(q, key, klen) == 0) {
                        const char* vp = eq + 1;
                        size_t vlen = len - (size_t)(vp - q);
                        while (vlen > 0 && isspace((unsigned char)*vp)) { vp++; vlen--; }
                        if (vlen >= 2u && ((vp[0] == '"' && vp[vlen - 1u] == '"') ||
                                           (vp[0] == '\'' && vp[vlen - 1u] == '\''))) {
                            vp++; vlen -= 2u;
                        }
                        if (vlen >= MULK_FMT_BUF) vlen = MULK_FMT_BUF - 1u;
                        memcpy(out, vp, vlen);
                        out[vlen] = '\0';
                        return out;
                    }
                }
            }
        }
        if (!nl) break;
        p = nl + 1;
    }
    return out;
}

MULK_FMT_UNUSED static inline int64_t mulk_ini_get_i64(
    const char* ini, const char* section, const char* key, int64_t def_val
) {
    const char* v = mulk_ini_get_str(ini, section, key);
    if (!v[0] || (v[0] != '-' && !isdigit((unsigned char)v[0]))) return def_val;
    return strtoll(v, NULL, 10);
}

#endif // MULK_FMT_TEXT_RT_H
