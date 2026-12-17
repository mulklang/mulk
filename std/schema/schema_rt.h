// std/schema/schema_rt.h
// Zero-GC, zero-ReDoS boundary validation helpers for `mulk.schema`
#ifndef MULK_SCHEMA_RT_H
#define MULK_SCHEMA_RT_H

#include <ctype.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifndef MULK_UNUSED
#if defined(__GNUC__) || defined(__clang__)
#define MULK_UNUSED __attribute__((unused))
#else
#define MULK_UNUSED
#endif
#endif

static char mulk_schema_err_buf[512] = "";
static char mulk_schema_agent_buf[512] = "";
static char mulk_schema_str_pool[4096];
static size_t mulk_schema_str_pos = 0;

MULK_UNUSED static inline const char* mulk_schema_last_error(void) {
    return mulk_schema_err_buf;
}

MULK_UNUSED static inline const char* mulk_schema_agent_hint(void) {
    return mulk_schema_agent_buf;
}

MULK_UNUSED static inline void mulk_schema_clear_err(void) {
    mulk_schema_err_buf[0] = '\0';
    mulk_schema_agent_buf[0] = '\0';
}

MULK_UNUSED static inline void mulk_schema_set_err(const char* field, const char* reason) {
    const char* f = field ? field : "_schema";
    const char* r = reason ? reason : "validation failed";
    snprintf(
        mulk_schema_err_buf,
        sizeof(mulk_schema_err_buf),
        "{\"%s\":[\"%s\"]}",
        f,
        r
    );
    snprintf(
        mulk_schema_agent_buf,
        sizeof(mulk_schema_agent_buf),
        "{\"tool\":\"mulk.schema\",\"ok\":false,\"field\":\"%s\",\"reason\":\"%s\",\"action\":\"fix_field_and_retry\"}",
        f,
        r
    );
}

MULK_UNUSED static inline const char* mulk_schema_pool_strdup(const char* s) {
    if (!s) return "";
    size_t n = strlen(s) + 1;
    if (n > sizeof(mulk_schema_str_pool)) return "";
    if (mulk_schema_str_pos + n > sizeof(mulk_schema_str_pool)) {
        mulk_schema_str_pos = 0;
    }
    char* dst = mulk_schema_str_pool + mulk_schema_str_pos;
    memcpy(dst, s, n);
    mulk_schema_str_pos += n;
    return dst;
}

MULK_UNUSED static inline bool mulk_schema_scan_bounds(
    const char* json,
    size_t max_bytes,
    size_t max_depth
) {
    if (!json) {
        mulk_schema_set_err("_root", "null input");
        return false;
    }
    size_t depth = 0;
    bool in_str = false;
    bool esc = false;
    bool saw_open = false;
    size_t i = 0;
    for (; json[i] != '\0'; ++i) {
        if (i >= max_bytes) {
            mulk_schema_set_err("_root", "payload exceeds maxBytes");
            return false;
        }
        char c = json[i];
        if (in_str) {
            if (esc) {
                esc = false;
            } else if (c == '\\') {
                esc = true;
            } else if (c == '"') {
                in_str = false;
            }
            continue;
        }
        if (c == '"') {
            in_str = true;
        } else if (c == '{' || c == '[') {
            if (c == '{' && !saw_open) saw_open = true;
            depth++;
            if (depth > max_depth) {
                mulk_schema_set_err("_root", "nesting exceeds maxDepth");
                return false;
            }
        } else if (c == '}' || c == ']') {
            if (depth == 0) {
                mulk_schema_set_err("_root", "unbalanced JSON braces");
                return false;
            }
            depth--;
        }
    }
    if (!saw_open || depth != 0 || in_str) {
        mulk_schema_set_err("_root", "malformed JSON object");
        return false;
    }
    return true;
}

MULK_UNUSED static inline const char* mulk_schema_skip_ws(const char* p) {
    while (*p && (*p == ' ' || *p == '\t' || *p == '\n' || *p == '\r')) ++p;
    return p;
}

MULK_UNUSED static inline int mulk_schema_hex_val(char c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return 10 + (c - 'a');
    if (c >= 'A' && c <= 'F') return 10 + (c - 'A');
    return -1;
}

MULK_UNUSED static inline bool mulk_schema_parse_hex4(const char* p, uint32_t* out) {
    uint32_t v = 0;
    for (int i = 0; i < 4; ++i) {
        int h = p[i] ? mulk_schema_hex_val(p[i]) : -1;
        if (h < 0) return false;
        v = (v << 4) | (uint32_t)h;
    }
    *out = v;
    return true;
}

MULK_UNUSED static inline void mulk_schema_emit_utf8(
    uint32_t cp, char* out, size_t* n, size_t cap
) {
    if (!out || cap == 0) return;
    if (cp <= 0x7Fu) {
        if (*n + 1u < cap) out[(*n)++] = (char)cp;
    } else if (cp <= 0x7FFu) {
        if (*n + 2u < cap) {
            out[(*n)++] = (char)(0xC0u | (cp >> 6));
            out[(*n)++] = (char)(0x80u | (cp & 0x3Fu));
        }
    } else if (cp <= 0xFFFFu) {
        if (*n + 3u < cap) {
            out[(*n)++] = (char)(0xE0u | (cp >> 12));
            out[(*n)++] = (char)(0x80u | ((cp >> 6) & 0x3Fu));
            out[(*n)++] = (char)(0x80u | (cp & 0x3Fu));
        }
    } else if (cp <= 0x10FFFFu) {
        if (*n + 4u < cap) {
            out[(*n)++] = (char)(0xF0u | (cp >> 18));
            out[(*n)++] = (char)(0x80u | ((cp >> 12) & 0x3Fu));
            out[(*n)++] = (char)(0x80u | ((cp >> 6) & 0x3Fu));
            out[(*n)++] = (char)(0x80u | (cp & 0x3Fu));
        }
    }
}

MULK_UNUSED static inline const char* mulk_schema_read_json_str(
    const char* p,
    char* out,
    size_t cap
) {
    if (*p != '"') return NULL;
    ++p;
    size_t n = 0;
    while (*p) {
        char c = *p++;
        if (c == '"') {
            if (out && cap > 0) {
                out[n < cap ? n : cap - 1] = '\0';
            }
            return p;
        }
        if (c == '\\' && *p) {
            char esc = *p++;
            if (esc == 'u') {
                uint32_t cp = 0;
                if (!mulk_schema_parse_hex4(p, &cp)) return NULL;
                p += 4;
                if (cp >= 0xD800u && cp <= 0xDBFFu && p[0] == '\\' && p[1] == 'u') {
                    uint32_t lo = 0;
                    if (mulk_schema_parse_hex4(p + 2, &lo) && lo >= 0xDC00u && lo <= 0xDFFFu) {
                        cp = 0x10000u + (((cp - 0xD800u) << 10) | (lo - 0xDC00u));
                        p += 6;
                    }
                }
                mulk_schema_emit_utf8(cp, out, &n, cap);
                continue;
            }
            switch (esc) {
                case '"': c = '"'; break;
                case '\\': c = '\\'; break;
                case '/': c = '/'; break;
                case 'b': c = '\b'; break;
                case 'f': c = '\f'; break;
                case 'n': c = '\n'; break;
                case 'r': c = '\r'; break;
                case 't': c = '\t'; break;
                default: c = esc; break;
            }
        }
        if (out && n + 1 < cap) {
            out[n++] = c;
        }
    }
    return NULL;
}

MULK_UNUSED static inline const char* mulk_schema_skip_val(const char* p) {
    p = mulk_schema_skip_ws(p);
    if (*p == '"') {
        return mulk_schema_read_json_str(p, NULL, 0);
    }
    if (*p == '{' || *p == '[') {
        int d = 0;
        bool in_s = false;
        bool esc = false;
        while (*p) {
            char c = *p++;
            if (in_s) {
                if (esc) esc = false;
                else if (c == '\\') esc = true;
                else if (c == '"') in_s = false;
            } else if (c == '"') {
                in_s = true;
            } else if (c == '{' || c == '[') {
                d++;
            } else if (c == '}' || c == ']') {
                d--;
                if (d == 0) return p;
            }
        }
        return NULL;
    }
    while (*p && *p != ',' && *p != '}' && *p != ']' && !isspace((unsigned char)*p)) {
        ++p;
    }
    return p;
}

MULK_UNUSED static inline bool mulk_schema_find_key(
    const char* json,
    const char* target_key,
    char* out_buf,
    size_t out_cap,
    bool* out_is_str
) {
    const char* p = mulk_schema_skip_ws(json);
    if (*p != '{') return false;
    ++p;
    char key_buf[128];
    while (*p) {
        p = mulk_schema_skip_ws(p);
        if (*p == '}') return false;
        if (*p == ',') { ++p; continue; }
        p = mulk_schema_read_json_str(p, key_buf, sizeof(key_buf));
        if (!p) return false;
        p = mulk_schema_skip_ws(p);
        if (*p != ':') return false;
        ++p;
        p = mulk_schema_skip_ws(p);
        bool match = strcmp(key_buf, target_key) == 0;
        if (*p == '"') {
            p = mulk_schema_read_json_str(p, match ? out_buf : NULL, match ? out_cap : 0);
            if (!p) return false;
            if (match) {
                if (out_is_str) *out_is_str = true;
                return true;
            }
        } else {
            const char* start = p;
            p = mulk_schema_skip_val(p);
            if (!p) return false;
            if (match) {
                size_t len = (size_t)(p - start);
                if (out_buf && out_cap > 0) {
                    size_t copy_n = len < out_cap - 1 ? len : out_cap - 1;
                    memcpy(out_buf, start, copy_n);
                    out_buf[copy_n] = '\0';
                }
                if (out_is_str) *out_is_str = false;
                return true;
            }
        }
    }
    return false;
}

MULK_UNUSED static inline bool mulk_schema_has_unknown_key(
    const char* json,
    const char* const* allowed,
    size_t allowed_count,
    char* bad_key,
    size_t bad_cap
) {
    const char* p = mulk_schema_skip_ws(json);
    if (*p != '{') return false;
    ++p;
    char key_buf[128];
    while (*p) {
        p = mulk_schema_skip_ws(p);
        if (*p == '}') return false;
        if (*p == ',') { ++p; continue; }
        p = mulk_schema_read_json_str(p, key_buf, sizeof(key_buf));
        if (!p) return false;
        bool known = false;
        for (size_t i = 0; i < allowed_count; ++i) {
            if (strcmp(key_buf, allowed[i]) == 0) {
                known = true;
                break;
            }
        }
        if (!known) {
            if (bad_key && bad_cap > 0) {
                snprintf(bad_key, bad_cap, "%s", key_buf);
            }
            return true;
        }
        p = mulk_schema_skip_ws(p);
        if (*p != ':') return false;
        ++p;
        p = mulk_schema_skip_val(p);
        if (!p) return false;
    }
    return false;
}

MULK_UNUSED static inline bool mulk_schema_is_email(const char* s) {
    if (!s || !*s) return false;
    const char* at = strchr(s, '@');
    if (!at || at == s || strchr(at + 1, '@')) return false;
    const char* dot = strchr(at + 1, '.');
    return dot && dot > at + 1 && dot[1] != '\0';
}

MULK_UNUSED static inline bool mulk_schema_is_uuid(const char* s) {
    if (!s || strlen(s) != 36) return false;
    for (size_t i = 0; i < 36; ++i) {
        if (i == 8 || i == 13 || i == 18 || i == 23) {
            if (s[i] != '-') return false;
        } else if (!isxdigit((unsigned char)s[i])) {
            return false;
        }
    }
    return true;
}

MULK_UNUSED static inline int mulk_schema_muid_b32_val(char ch) {
    if (ch >= 'a' && ch <= 'z') ch = (char)(ch - 'a' + 'A');
    if (ch == 'O') ch = '0';
    if (ch == 'I' || ch == 'L') ch = '1';
    static const char* B32 = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    for (int i = 0; i < 32; ++i) {
        if (B32[i] == ch) return i;
    }
    return -1;
}

MULK_UNUSED static inline bool mulk_schema_is_muid(const char* s) {
    if (!s) return false;
    if (mulk_schema_is_uuid(s)) return true;
    const char* und = strrchr(s, '_');
    const char* pay = und ? (und + 1) : s;
    if (und && und == s) return false;
    if (strlen(pay) != 52u) return false;
    uint8_t raw[32];
    uint32_t acc = 0;
    int bits = 0;
    int wi = 0;
    for (int i = 0; i < 52; ++i) {
        int v = mulk_schema_muid_b32_val(pay[i]);
        if (v < 0) return false;
        acc = (acc << 5) | (uint32_t)v;
        bits += 5;
        if (bits >= 8 && wi < 32) {
            bits -= 8;
            raw[wi++] = (uint8_t)((acc >> bits) & 0xFFu);
        }
    }
    if (wi != 32 || (acc & 0x0Fu) != 0) return false;
    uint16_t crc = 0xFFFFu;
    for (int i = 0; i < 32; ++i) {
        if (i == 13 || i == 14) continue;
        crc ^= (uint16_t)((uint16_t)raw[i] << 8);
        for (int b = 0; b < 8; ++b) {
            if (crc & 0x8000u) crc = (uint16_t)((crc << 1) ^ 0x1021u);
            else crc = (uint16_t)(crc << 1);
        }
    }
    uint16_t got = (uint16_t)(((uint16_t)raw[13] << 8) | (uint16_t)raw[14]);
    return crc == got;
}

MULK_UNUSED static inline bool mulk_schema_is_url(const char* s) {
    if (!s) return false;
    return (strncmp(s, "https://", 8) == 0 && s[8] != '\0')
        || (strncmp(s, "http://", 7) == 0 && s[7] != '\0');
}

MULK_UNUSED static inline bool mulk_schema_is_ipv4(const char* s) {
    if (!s || !*s) return false;
    int parts = 0;
    const char* p = s;
    while (*p) {
        if (!isdigit((unsigned char)*p)) return false;
        long val = 0;
        int digits = 0;
        while (isdigit((unsigned char)*p)) {
            val = val * 10 + (*p - '0');
            ++p;
            ++digits;
            if (digits > 3 || val > 255) return false;
        }
        parts++;
        if (*p == '.') {
            ++p;
            if (!*p) return false;
        } else if (*p != '\0') {
            return false;
        }
    }
    return parts == 4;
}

MULK_UNUSED static inline bool mulk_schema_is_hostname(const char* s) {
    if (!s || !*s || strlen(s) > 253) return false;
    bool has_dot = false;
    int label_len = 0;
    for (const char* p = s; *p; ++p) {
        char c = *p;
        if (c == '.') {
            if (label_len == 0 || *(p - 1) == '-') return false;
            has_dot = true;
            label_len = 0;
        } else if (isalnum((unsigned char)c) || c == '-') {
            if (label_len == 0 && c == '-') return false;
            label_len++;
            if (label_len > 63) return false;
        } else {
            return false;
        }
    }
    return label_len > 0 && *(s + strlen(s) - 1) != '-' && (has_dot || strcmp(s, "localhost") == 0);
}

MULK_UNUSED static inline bool mulk_schema_is_slug(const char* s) {
    if (!s || !*s) return false;
    for (const char* p = s; *p; ++p) {
        char c = *p;
        if (!((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '-')) return false;
        if (c == '-' && (p == s || *(p + 1) == '\0' || *(p + 1) == '-')) return false;
    }
    return true;
}

MULK_UNUSED static inline bool mulk_schema_is_mac(const char* s) {
    if (!s || strlen(s) != 17) return false;
    for (size_t i = 0; i < 17; ++i) {
        if ((i % 3) == 2) {
            if (s[i] != ':' && s[i] != '-') return false;
        } else if (!isxdigit((unsigned char)s[i])) {
            return false;
        }
    }
    return true;
}

MULK_UNUSED static inline bool mulk_schema_is_isodate(const char* s) {
    if (!s || strlen(s) != 10) return false;
    for (size_t i = 0; i < 10; ++i) {
        if (i == 4 || i == 7) {
            if (s[i] != '-') return false;
        } else if (!isdigit((unsigned char)s[i])) {
            return false;
        }
    }
    int mo = (s[5] - '0') * 10 + (s[6] - '0');
    int da = (s[8] - '0') * 10 + (s[9] - '0');
    return mo >= 1 && mo <= 12 && da >= 1 && da <= 31;
}

MULK_UNUSED static inline bool mulk_schema_is_semver(const char* s) {
    if (!s || !*s) return false;
    const char* p = s;
    for (int part = 0; part < 3; ++part) {
        if (!isdigit((unsigned char)*p)) return false;
        while (isdigit((unsigned char)*p)) ++p;
        if (part < 2) {
            if (*p != '.') return false;
            ++p;
        }
    }
    return *p == '\0' || *p == '-' || *p == '+';
}

MULK_UNUSED static inline bool mulk_schema_find_form_key(
    const char* form,
    const char* key,
    char* val_buf,
    size_t val_cap,
    bool* is_string
) {
    if (!form || !key || !val_buf || val_cap == 0) return false;
    size_t klen = strlen(key);
    const char* p = form;
    while (*p) {
        while (*p == '&') ++p;
        const char* eq = strchr(p, '=');
        if (!eq) break;
        const char* amp = strchr(eq + 1, '&');
        size_t end_off = amp ? (size_t)(amp - (eq + 1)) : strlen(eq + 1);
        if ((size_t)(eq - p) == klen && strncmp(p, key, klen) == 0) {
            size_t copy = end_off < val_cap - 1 ? end_off : val_cap - 1;
            memcpy(val_buf, eq + 1, copy);
            val_buf[copy] = '\0';
            if (is_string) *is_string = true;
            return true;
        }
        p = amp ? amp + 1 : (eq + 1 + end_off);
    }
    return false;
}

MULK_UNUSED static inline void mulk_schema_upper_snake(const char* src, char* dst, size_t cap) {
    if (!dst || cap == 0) return;
    size_t j = 0;
    for (size_t i = 0; src && src[i] && j + 2 < cap; ++i) {
        unsigned char c = (unsigned char)src[i];
        if (i > 0 && isupper(c) && (islower((unsigned char)src[i - 1]) || isdigit((unsigned char)src[i - 1]))) {
            dst[j++] = '_';
        }
        dst[j++] = (char)toupper(c);
    }
    dst[j] = '\0';
}

MULK_UNUSED static inline bool mulk_schema_scan_dotenv_buf(
    const char* dotenv,
    const char* key_exact,
    const char* key_upper,
    char* val_buf,
    size_t val_cap
) {
    const char* p = dotenv;
    while (p && *p) {
        const char* nl = strchr(p, '\n');
        size_t len = nl ? (size_t)(nl - p) : strlen(p);
        while (len > 0 && (*p == ' ' || *p == '\t' || *p == '\r')) { p++; len--; }
        while (len > 0 && (p[len - 1] == ' ' || p[len - 1] == '\t' || p[len - 1] == '\r')) { len--; }
        if (len > 0 && p[0] != '#') {
            if (len > 7 && strncmp(p, "export", 6) == 0 && (p[6] == ' ' || p[6] == '\t')) {
                p += 6; len -= 6;
                while (len > 0 && (*p == ' ' || *p == '\t')) { p++; len--; }
            }
            const char* eq = (const char*)memchr(p, '=', len);
            if (eq) {
                const char* kp = p;
                size_t kl = (size_t)(eq - p);
                while (kl > 0 && (kp[kl - 1] == ' ' || kp[kl - 1] == '\t')) kl--;
                const char* vp = eq + 1;
                size_t vl = len - (size_t)(eq - p) - 1;
                while (vl > 0 && (*vp == ' ' || *vp == '\t')) { vp++; vl--; }
                if (vl >= 2 && ((vp[0] == '"' && vp[vl - 1] == '"') || (vp[0] == '\'' && vp[vl - 1] == '\''))) {
                    vp++; vl -= 2;
                }
                bool match = ((key_exact && kl == strlen(key_exact) && strncmp(kp, key_exact, kl) == 0) ||
                              (key_upper && kl == strlen(key_upper) && strncmp(kp, key_upper, kl) == 0));
                if (match) {
                    size_t copy = vl < val_cap - 1 ? vl : val_cap - 1;
                    memcpy(val_buf, vp, copy);
                    val_buf[copy] = '\0';
                    return true;
                }
            }
        }
        p = nl ? nl + 1 : (p + strlen(p));
    }
    return false;
}

MULK_UNUSED static inline bool mulk_schema_find_env_key(
    const char* prefix,
    const char* key,
    char* val_buf,
    size_t val_cap,
    bool* is_string
) {
    if (!key || !val_buf || val_cap == 0) return false;
    char key_upper[128];
    mulk_schema_upper_snake(key, key_upper, sizeof(key_upper));

    if (prefix && strchr(prefix, '=') != NULL) {
        if (mulk_schema_scan_dotenv_buf(prefix, key, key_upper, val_buf, val_cap)) {
            if (is_string) *is_string = true;
            return true;
        }
        return false;
    }

    char env_name[128];
    const char* v = NULL;
    if (prefix && *prefix) {
        snprintf(env_name, sizeof(env_name), "%s_%s", prefix, key);
        v = getenv(env_name);
        if (!v) {
            char pfx_upper[64];
            mulk_schema_upper_snake(prefix, pfx_upper, sizeof(pfx_upper));
            snprintf(env_name, sizeof(env_name), "%s_%s", pfx_upper, key_upper);
            v = getenv(env_name);
        }
    } else {
        v = getenv(key);
        if (!v) v = getenv(key_upper);
    }
    if (!v) return false;
    snprintf(val_buf, val_cap, "%s", v);
    if (is_string) *is_string = true;
    return true;
}

MULK_UNUSED static inline bool mulk_schema_wire_check(const char* wire, size_t expected_fields) {
    if (!wire || strlen(wire) < 6) {
        mulk_schema_set_err("_wire", "invalid @wire binary frame header");
        return false;
    }
    if (strncmp(wire, "MWIR:", 5) != 0) {
        mulk_schema_set_err("_wire", "missing MWIR: wire frame magic");
        return false;
    }
    size_t sep_count = 0;
    for (const char* p = wire + 5; *p; ++p) {
        if (*p == '|') sep_count++;
    }
    if (sep_count + 1 < expected_fields) {
        mulk_schema_set_err("_wire", "truncated @wire frame fields");
        return false;
    }
    return true;
}

#endif // MULK_SCHEMA_RT_H
